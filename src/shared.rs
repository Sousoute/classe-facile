//! Où vit la liste du collège : un dossier de l'ordinateur, ou un dossier
//! Nextcloud joint directement par Internet, sans rien installer.
//!
//! La connexion suit le « Login flow v2 » de Nextcloud : le professeur
//! accepte dans son navigateur, et l'application reçoit un mot de passe rien
//! que pour elle, révocable dans les réglages du compte. Elle ne voit jamais
//! le vrai mot de passe.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::http::{Request, Response};

const TIMEOUT: Duration = Duration::from_secs(20);
/// La liste d'un collège pèse moins de 200 Ko.
const MAX_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, PartialEq, Default)]
pub(crate) struct Account {
    /// « https://nuage.exemple.fr », sans barre finale.
    pub(crate) server: String,
    pub(crate) login: String,
    /// Mot de passe d'application.
    password: String,
    /// Identifiant interne du compte, parfois différent de `login`.
    user: String,
    /// Dossier partagé, à la racine des fichiers ; vide tant qu'il n'est pas choisi.
    #[serde(default)]
    pub(crate) folder: String,
}

/// Le mot de passe ne s'écrit jamais dans un message.
impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} sur {}", self.login, self.server)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    Folder(PathBuf),
    Cloud(Account),
}

/// Un fichier et sa version, pour ne pas écraser celle d'un autre.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stored {
    pub(crate) bytes: Vec<u8>,
    pub(crate) version: String,
}

/// À quelle condition écrire.
pub(crate) enum Expect<'a> {
    Any,
    /// La version lue (`None` : le fichier n'existait pas).
    Version(Option<&'a str>),
}

const CHANGED: &str =
    "la liste a été modifiée entre-temps par quelqu’un d’autre : recommencez l’import";

impl Source {
    pub(crate) fn get(&self, name: &str) -> Result<Option<Stored>, String> {
        match self {
            Source::Folder(folder) => match std::fs::read(folder.join(name)) {
                Ok(bytes) => Ok(Some(Stored {
                    version: file_version(&folder.join(name)).unwrap_or_default(),
                    bytes,
                })),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && folder.is_dir() => Ok(None),
                Err(e) => Err(format!("Dossier partagé inaccessible : {e}.")),
            },
            Source::Cloud(account) => account.get(name),
        }
    }

    pub(crate) fn put(&self, name: &str, bytes: &[u8], expect: Expect) -> Result<(), String> {
        match self {
            Source::Folder(folder) => {
                let path = folder.join(name);
                if let Expect::Version(version) = expect
                    && file_version(&path).as_deref() != version
                {
                    return Err(CHANGED.into());
                }
                if let Some(parent) = path.parent().filter(|_| folder.is_dir()) {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                crate::snapshots::write_durably(&path, bytes)
            }
            Source::Cloud(account) => account.put(name, bytes, expect),
        }
    }

    /// Noms des fichiers d'un sous-dossier ; vide s'il n'existe pas.
    pub(crate) fn list(&self, sub: &str) -> Result<Vec<String>, String> {
        match self {
            Source::Folder(folder) => Ok(std::fs::read_dir(folder.join(sub))
                .map(|files| {
                    files
                        .flatten()
                        .map(|f| f.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default()),
            Source::Cloud(account) => Ok(account
                .entries(&format!("{}/{sub}", account.folder))?
                .unwrap_or_default()
                .into_iter()
                .filter(|(_, folder)| !folder)
                .map(|(name, _)| name)
                .collect()),
        }
    }
}

fn file_version(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let at = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(format!("{}-{}", at.as_nanos(), meta.len()))
}

/// Proxy réglé dans Windows, courant dans les collèges. Ailleurs, ce sont les
/// variables d'environnement qui le disent, et `ureq` les lit.
#[cfg(windows)]
fn system_proxy() -> Option<ureq::Proxy> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
        ])
        .creation_flags(NO_WINDOW)
        .output()
        .ok()?;
    ureq::Proxy::new(&registry_proxy(&String::from_utf8_lossy(&out.stdout))?).ok()
}

/// Lit la réponse de `reg query` : « ProxyEnable  REG_DWORD  0x1 », puis
/// « ProxyServer  REG_SZ  hote:3128 » ou « http=…;https=… ».
#[cfg_attr(not(windows), allow(dead_code))]
fn registry_proxy(listing: &str) -> Option<String> {
    let value = |name: &str| {
        listing.lines().find_map(|line| {
            let mut words = line.split_whitespace();
            (words.next()? == name).then(|| words.nth(1).map(str::to_owned))?
        })
    };
    if value("ProxyEnable")? != "0x1" {
        return None;
    }
    let server = value("ProxyServer")?;
    let host = if server.contains('=') {
        server
            .split(';')
            .find_map(|part| part.strip_prefix("https="))?
            .to_owned()
    } else {
        server
    };
    let host = host.trim_start_matches("http://");
    (!host.is_empty()).then(|| format!("http://{host}"))
}

fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        let system = if cfg!(windows) { "Windows" } else { "Linux" };
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .allow_non_standard_methods(true)
            // Nom de l'appareil dans les réglages Nextcloud.
            .user_agent(format!("Classe Facile ({system})"))
            // Les certificats de l'ordinateur : ceux du filtre du collège y sont.
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            );
        #[cfg(windows)]
        let config = match system_proxy() {
            Some(proxy) => config.proxy(Some(proxy)),
            None => config,
        };
        config.build().into()
    })
}

fn send(request: Request<Vec<u8>>) -> Result<Response<ureq::Body>, String> {
    agent().run(request).map_err(|e| match e {
        ureq::Error::Timeout(_) => "Nextcloud ne répond pas : réessayez plus tard.".to_owned(),
        ureq::Error::HostNotFound => {
            "Serveur introuvable : vérifiez l’adresse et la connexion à Internet.".to_owned()
        }
        e => format!(
            "Connexion à Nextcloud impossible : vérifiez Internet, ou le filtre du collège ({e})."
        ),
    })
}

fn body(response: Response<ureq::Body>) -> Result<Vec<u8>, String> {
    response
        .into_body()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .map_err(|e| format!("Réponse de Nextcloud interrompue ({e})."))
}

fn refused(status: u16) -> String {
    match status {
        401 => "Nextcloud refuse la connexion : déconnectez-vous, puis reconnectez-vous.".into(),
        403 => "Votre compte n’a pas le droit de modifier ce dossier.".into(),
        404 => "Le dossier partagé est introuvable dans votre Nextcloud.".into(),
        423 => "Le fichier est utilisé par quelqu’un d’autre : réessayez dans un instant.".into(),
        503 => "Nextcloud est en maintenance : réessayez plus tard.".into(),
        507 => "Il n’y a plus de place dans ce Nextcloud.".into(),
        _ => format!("Nextcloud a répondu par une erreur ({status})."),
    }
}

/// Encode un chemin, en gardant ses barres.
fn encode(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .chain([0u8, 0].iter())
            .take(3)
            .fold(0u32, |n, b| (n << 8) | u32::from(*b));
        for k in 0..4 {
            out.push(if k <= chunk.len() {
                TABLE[(n >> (18 - 6 * k)) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    out
}

/// Contenu d'un dossier d'après la réponse WebDAV : (nom, est un dossier). Le
/// premier élément est le dossier lui-même.
fn parse_entries(xml: &str) -> Vec<(String, bool)> {
    xml.split("<d:response>")
        .skip(2)
        .filter_map(|part| {
            let href = part.split("<d:href>").nth(1)?.split("</d:href>").next()?;
            let path = decode(&href.replace("&amp;", "&"));
            let name = path.trim_end_matches('/').rsplit('/').next()?.to_owned();
            Some((name, part.contains("<d:collection/>")))
        })
        .collect()
}

/// « nuage.exemple.fr/ » → « https://nuage.exemple.fr ». L'adresse copiée du
/// navigateur (« …/apps/files/… ») convient aussi. Jamais de connexion en
/// clair, sauf vers cet ordinateur.
pub(crate) fn server_address(typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    let (scheme, rest) = match typed.split_once("://") {
        Some((scheme, rest)) => (scheme.to_lowercase(), rest),
        None => ("https".to_owned(), typed),
    };
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let mut end = rest.len();
    for page in ["/index.php", "/apps/", "/login", "/remote.php", "/s/"] {
        end = end.min(rest.find(page).unwrap_or(end));
    }
    let rest = rest[..end].trim_end_matches('/');
    let host = rest.split(['/', ':']).next().unwrap_or("");
    let local = host == "localhost" || host == "127.0.0.1";
    if host.is_empty() || host.contains(char::is_whitespace) || !(local || host.contains('.')) {
        return Err("Cette adresse n’est pas celle d’un site.".into());
    }
    if scheme != "https" && !(local && scheme == "http") {
        return Err("L’adresse doit commencer par https://.".into());
    }
    Ok(format!("{scheme}://{rest}"))
}

/// Connexion en attente de l'accord donné dans le navigateur.
#[derive(Clone)]
pub(crate) struct Pending {
    /// Page à ouvrir.
    pub(crate) login: String,
    endpoint: String,
    token: String,
}

/// Demande à Nextcloud une page de connexion.
pub(crate) fn start_login(server: &str) -> Result<Pending, String> {
    let not_nextcloud = || "Aucun Nextcloud ne répond à cette adresse.".to_owned();
    let request = Request::post(format!("{server}/index.php/login/v2"))
        .body(Vec::new())
        .map_err(|_| not_nextcloud())?;
    let response = send(request)?;
    if response.status() != 200 {
        return Err(not_nextcloud());
    }
    #[derive(Deserialize)]
    struct Poll {
        token: String,
        endpoint: String,
    }
    #[derive(Deserialize)]
    struct Start {
        poll: Poll,
        login: String,
    }
    let start: Start = serde_json::from_slice(&body(response)?).map_err(|_| not_nextcloud())?;
    // Les deux adresses viennent du serveur : mêmes exigences que pour lui.
    server_address(&start.login)?;
    server_address(&start.poll.endpoint)?;
    Ok(Pending {
        login: start.login,
        endpoint: start.poll.endpoint,
        token: start.poll.token,
    })
}

/// L'accord est-il donné ? `None` : pas encore.
pub(crate) fn poll_login(pending: &Pending) -> Result<Option<Account>, String> {
    let request = Request::post(&pending.endpoint)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!("token={}", encode(&pending.token)).into_bytes())
        .map_err(|e| e.to_string())?;
    let response = send(request)?;
    if response.status() == 404 {
        return Ok(None);
    }
    if response.status() != 200 {
        return Err(refused(response.status().as_u16()));
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Granted {
        server: String,
        login_name: String,
        app_password: String,
    }
    let granted: Granted = serde_json::from_slice(&body(response)?)
        .map_err(|_| "Réponse inattendue de Nextcloud.".to_owned())?;
    let mut account = Account {
        server: server_address(&granted.server)?,
        user: granted.login_name.clone(),
        login: granted.login_name,
        password: granted.app_password,
        folder: String::new(),
    };
    account.user = account.user_id()?;
    Ok(Some(account))
}

impl Account {
    fn request(&self, method: &str, url: String) -> ureq::http::request::Builder {
        let basic = base64(format!("{}:{}", self.login, self.password).as_bytes());
        Request::builder()
            .method(method)
            .uri(url)
            .header("Authorization", format!("Basic {basic}"))
            .header("OCS-APIRequest", "true")
    }

    fn call(
        &self,
        request: ureq::http::request::Builder,
        body: &[u8],
    ) -> Result<Response<ureq::Body>, String> {
        send(request.body(body.to_vec()).map_err(|e| e.to_string())?)
    }

    fn file_url(&self, path: &str) -> String {
        format!(
            "{}/remote.php/dav/files/{}/{}",
            self.server,
            encode(&self.user),
            encode(path.trim_matches('/'))
        )
    }

    fn user_id(&self) -> Result<String, String> {
        let url = format!("{}/ocs/v2.php/cloud/user?format=json", self.server);
        let response = self.call(self.request("GET", url), &[])?;
        if response.status() != 200 {
            return Err(refused(response.status().as_u16()));
        }
        let value: serde_json::Value = serde_json::from_slice(&body(response)?)
            .map_err(|_| "Réponse inattendue de Nextcloud.".to_owned())?;
        value["ocs"]["data"]["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "Réponse inattendue de Nextcloud.".into())
    }

    /// Contenu d'un dossier ; `None` s'il n'existe pas.
    fn entries(&self, path: &str) -> Result<Option<Vec<(String, bool)>>, String> {
        let request = self
            .request("PROPFIND", self.file_url(path))
            .header("Depth", "1");
        let response = self.call(request, &[])?;
        match response.status().as_u16() {
            207 => Ok(Some(parse_entries(&String::from_utf8_lossy(&body(
                response,
            )?)))),
            404 => Ok(None),
            status => Err(refused(status)),
        }
    }

    /// Dossiers à la racine du compte, partagés compris.
    pub(crate) fn folders(&self) -> Result<Vec<String>, String> {
        let mut folders: Vec<String> = self
            .entries("")?
            .unwrap_or_default()
            .into_iter()
            .filter(|(name, folder)| *folder && !name.starts_with('.'))
            .map(|(name, _)| name)
            .collect();
        folders.sort_by_cached_key(|f| crate::library::normalize(f));
        Ok(folders)
    }

    fn get(&self, name: &str) -> Result<Option<Stored>, String> {
        let url = self.file_url(&format!("{}/{name}", self.folder));
        let response = self.call(self.request("GET", url), &[])?;
        match response.status().as_u16() {
            200 => {
                let version = response
                    .headers()
                    .get("ETag")
                    .and_then(|v| v.to_str().ok())
                    // Un serveur qui compresse ajoute « -gzip » : ce n'est pas
                    // la version que Nextcloud attend en retour.
                    .map(|v| v.trim_start_matches("W/").replace("-gzip", ""))
                    .unwrap_or_default();
                Ok(Some(Stored {
                    bytes: body(response)?,
                    version,
                }))
            }
            // Pas de fichier, ou plus de dossier ? Ce n'est pas la même chose.
            404 => match self.entries(&self.folder)? {
                Some(_) => Ok(None),
                None => Err(refused(404)),
            },
            status => Err(refused(status)),
        }
    }

    fn put(&self, name: &str, bytes: &[u8], expect: Expect) -> Result<(), String> {
        let path = format!("{}/{name}", self.folder);
        let attempt = || {
            let mut request = self
                .request("PUT", self.file_url(&path))
                .header("Content-Type", "application/json");
            request = match &expect {
                Expect::Any => request,
                Expect::Version(Some(version)) => request.header("If-Match", *version),
                Expect::Version(None) => request.header("If-None-Match", "*"),
            };
            self.call(request, bytes).map(|r| r.status().as_u16())
        };
        let mut status = attempt()?;
        // Le sous-dossier manque : on le crée, une fois.
        if matches!(status, 404 | 409)
            && let Some((sub, _)) = name.rsplit_once('/')
        {
            let url = self.file_url(&format!("{}/{sub}", self.folder));
            self.call(self.request("MKCOL", url), &[])?;
            status = attempt()?;
        }
        match status {
            200..=299 => Ok(()),
            412 => Err(CHANGED.into()),
            status => Err(refused(status)),
        }
    }

    /// Rend le mot de passe d'application : il ne marche plus ensuite.
    pub(crate) fn revoke(&self) {
        let url = format!("{}/ocs/v2.php/core/apppassword", self.server);
        let _ = self.call(self.request("DELETE", url), &[]);
    }
}

// ---------------------------------------------------------------------------
// Le compte, gardé à part des données : ni les profils exportés ni les
// sauvegardes ne l'emportent.
// ---------------------------------------------------------------------------

fn account_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile/nextcloud.json"))
        .unwrap_or_else(|| PathBuf::from("nextcloud.json"))
}

/// Chiffré avec le mot de passe des données, quand il y en a un.
fn data_password() -> Option<String> {
    crate::storage::store_password().lock().ok()?.clone()
}

pub(crate) fn load_account() -> Option<Account> {
    let bytes = std::fs::read(account_path()).ok()?;
    let plain = if bytes.starts_with(b"CFENC1") {
        crate::storage::decrypt_store(&bytes, data_password()?.as_bytes())?
    } else {
        bytes
    };
    serde_json::from_slice(&plain).ok()
}

pub(crate) fn save_account(account: Option<&Account>) -> Result<(), String> {
    let path = account_path();
    let Some(account) = account else {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    };
    let mut bytes = serde_json::to_vec(account).map_err(|e| e.to_string())?;
    if let Some(password) = data_password() {
        bytes = crate::storage::encrypt_store(&bytes, password.as_bytes())
            .ok_or_else(|| "chiffrement impossible".to_owned())?;
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    write_private(&path, &bytes).map_err(|e| e.to_string())
}

/// Lisible par ce compte seulement.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let temp = path.with_extension("tmp");
    let _ = std::fs::remove_file(&temp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses_du_serveur() {
        let ok =
            |typed: &str, wanted: &str| assert_eq!(server_address(typed).as_deref(), Ok(wanted));
        ok(" nuage.exemple.fr/ ", "https://nuage.exemple.fr");
        ok(
            "https://nuage.exemple.fr/index.php/apps/files/?dir=/",
            "https://nuage.exemple.fr",
        );
        ok(
            "https://exemple.fr/nextcloud/apps/files/files",
            "https://exemple.fr/nextcloud",
        );
        ok("http://localhost:8099", "http://localhost:8099");
        for wrong in [
            "",
            "nuage",
            "http://nuage.exemple.fr",
            "ftp://a.fr",
            "mon nuage.fr",
        ] {
            assert!(server_address(wrong).is_err(), "{wrong}");
        }
        // Un nom qui commence par « localhost » n'est pas cet ordinateur.
        assert!(server_address("http://localhost.pirate.fr").is_err());
        assert!(server_address("http://localhost@pirate.fr").is_err());
    }

    #[test]
    fn encodages() {
        assert_eq!(
            encode("Classe été/a b.json"),
            "Classe%20%C3%A9t%C3%A9/a%20b.json"
        );
        assert_eq!(decode("Classe%20%C3%A9t%C3%A9 100%"), "Classe été 100%");
        for (text, wanted) in [
            ("", ""),
            ("a", "YQ=="),
            ("ab", "YWI="),
            ("abc", "YWJj"),
            ("é:x?", "w6k6eD8="),
        ] {
            assert_eq!(base64(text.as_bytes()), wanted);
        }
    }

    #[test]
    fn contenu_d_un_dossier() {
        let xml = "<d:multistatus><d:response><d:href>/remote.php/dav/files/p/</d:href>\
            <d:collection/></d:response><d:response><d:href>/remote.php/dav/files/p/Classe%20A&amp;B/\
            </d:href><d:collection/></d:response><d:response><d:href>/remote.php/dav/files/p/x.pdf\
            </d:href><d:resourcetype/></d:response></d:multistatus>";
        assert_eq!(
            parse_entries(xml),
            [("Classe A&B".to_owned(), true), ("x.pdf".to_owned(), false)]
        );
    }

    #[test]
    fn proxy_de_windows() {
        let listing = |on: &str, server: &str| {
            format!(
                "\r\nHKEY_CURRENT_USER\\Software\r\n    ProxyEnable    REG_DWORD    {on}\r\n    ProxyServer    REG_SZ    {server}\r\n"
            )
        };
        let read = |on, server| registry_proxy(&listing(on, server));
        assert_eq!(
            read("0x1", "172.16.0.1:3128").as_deref(),
            Some("http://172.16.0.1:3128")
        );
        assert_eq!(
            read("0x1", "http=a:1;https=b:2").as_deref(),
            Some("http://b:2")
        );
        assert_eq!(read("0x0", "172.16.0.1:3128"), None);
        assert_eq!(registry_proxy(""), None);
    }

    #[test]
    fn dossier_local_ne_pas_ecraser_la_version_d_un_autre() {
        let dir = std::env::temp_dir().join(format!("cf-partage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = Source::Folder(dir.clone());
        source.put("a.json", b"un", Expect::Version(None)).unwrap();
        assert!(
            source
                .put("a.json", b"deux", Expect::Version(None))
                .is_err()
        );
        let read = source.get("a.json").unwrap().unwrap();
        source
            .put("a.json", b"trois !", Expect::Version(Some(&read.version)))
            .unwrap();
        assert!(
            source
                .put("a.json", b"quatre", Expect::Version(Some(&read.version)))
                .is_err()
        );
        source.put("sous/b.json", b"{}", Expect::Any).unwrap();
        assert_eq!(source.list("sous").unwrap(), ["b.json"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(source.get("a.json").is_err());
    }

    /// Un site en HTTPS est joint avec les certificats de l'ordinateur ; ce
    /// n'est pas un Nextcloud, et c'est ce que dit l'erreur. Demande Internet.
    #[test]
    #[ignore]
    fn certificats_du_systeme() {
        assert_eq!(
            start_login("https://github.com").err().as_deref(),
            Some("Aucun Nextcloud ne répond à cette adresse.")
        );
    }

    /// Contre un vrai Nextcloud d'essai : `CF_NC="http://localhost:8099|login|
    /// mot de passe|dossier" cargo test vrai_nextcloud -- --ignored`.
    #[test]
    #[ignore]
    fn vrai_nextcloud() {
        let env = std::env::var("CF_NC").unwrap();
        let parts: Vec<&str> = env.split('|').collect();
        let mut account = Account {
            server: server_address(parts[0]).unwrap(),
            login: parts[1].into(),
            password: parts[2].into(),
            user: String::new(),
            folder: parts[3].into(),
        };
        account.user = account.user_id().unwrap();
        assert!(account.folders().unwrap().contains(&account.folder));
        let source = Source::Cloud(account.clone());
        assert_eq!(source.get("essai.json"), Ok(None));
        source
            .put("essai.json", b"un", Expect::Version(None))
            .unwrap();
        assert_eq!(
            source.put("essai.json", b"x", Expect::Version(None)),
            Err(CHANGED.into())
        );
        let read = source.get("essai.json").unwrap().unwrap();
        assert_eq!(read.bytes, b"un");
        // Deux écritures dans la même seconde ont la même version.
        std::thread::sleep(Duration::from_millis(1200));
        source
            .put("essai.json", b"deux", Expect::Version(Some(&read.version)))
            .unwrap();
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(
            source.put("essai.json", b"x", Expect::Version(Some(&read.version))),
            Err(CHANGED.into())
        );
        assert_eq!(source.list("essais").unwrap(), Vec::<String>::new());
        source.put("essais/é b.json", b"{}", Expect::Any).unwrap();
        assert_eq!(source.list("essais").unwrap(), ["é b.json"]);
        for name in ["essai.json", "essais"] {
            let url = account.file_url(&format!("{}/{name}", account.folder));
            account.call(account.request("DELETE", url), &[]).unwrap();
        }
        let lost = Source::Cloud(Account {
            folder: "Absent".into(),
            ..account.clone()
        });
        assert!(
            lost.get("essai.json").is_err(),
            "dossier absent : une erreur"
        );
        let wrong = Account {
            password: "faux".into(),
            ..account
        };
        assert!(wrong.folders().unwrap_err().contains("refuse"));
    }
}
