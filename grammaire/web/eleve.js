// Espace élève : connexion par code, leçons, cartes (Leitner), exercices,
// jeux et révision du jour. Les réponses partent dans une file d'attente
// locale : sans réseau, rien n'est perdu, tout part au retour de la connexion.

import * as C from './commun.js';

const $ = (s) => document.querySelector(s);
const app = $('#app');
const bandeau = $('#bandeau');
const stocke = {
  lire: (k, d) => { try { return JSON.parse(localStorage.getItem(k)) ?? d; } catch { return d; } },
  ecrire: (k, v) => localStorage.setItem(k, JSON.stringify(v)),
};
let jeton = localStorage.getItem('g-jeton') || '';
let etat = stocke.lire('g-etat', null);
let horsLigne = false;

// ---------- Réseau ----------

async function api(chemin, corps) {
  const r = await fetch(chemin, {
    method: corps ? 'POST' : 'GET',
    headers: { 'Content-Type': 'application/json', ...(jeton ? { Authorization: 'Bearer ' + jeton } : {}) },
    body: corps ? JSON.stringify(corps) : undefined,
  });
  const d = await r.json().catch(() => ({}));
  if (r.status === 401 && chemin !== '/api/eleve/connexion') {
    deconnecter(d.erreur);
    throw new Error(d.erreur);
  }
  if (!r.ok) throw Object.assign(new Error(d.erreur || 'Erreur du serveur.'), { statut: r.status });
  return d;
}

function majEtat(d) {
  if (!d || !d.eleve) return;
  const { resultats, jeton: _j, ...reste } = d;
  etat = reste;
  stocke.ecrire('g-etat', etat);
}

function majBandeau() {
  const n = stocke.lire('g-file', []).length;
  bandeau.classList.toggle('cache', !(horsLigne && n));
  bandeau.textContent = `Hors connexion : ${n} réponse${n > 1 ? 's' : ''} seront envoyées dès le retour du réseau.`;
}

/** Ajoute des réponses à la file et tente l'envoi. */
function envoyer(reponses) {
  stocke.ecrire('g-file', [...stocke.lire('g-file', []), ...reponses]);
  vider();
}

let envoiEnCours = null;
function vider() {
  if (envoiEnCours) return envoiEnCours;
  envoiEnCours = (async () => {
    const file = stocke.lire('g-file', []);
    if (!file.length || !jeton) return;
    const lot = file.slice(0, 200);
    try {
      const d = await api('/api/eleve/reponses', { reponses: lot });
      const partis = new Set(lot.map((r) => r.u));
      stocke.ecrire('g-file', stocke.lire('g-file', []).filter((r) => !partis.has(r.u)));
      majEtat(d);
      horsLigne = false;
    } catch (e) {
      // Une erreur 4xx (point fermé entre-temps…) ne doit pas bloquer la file pour toujours.
      if (e.statut && e.statut < 500) stocke.ecrire('g-file', stocke.lire('g-file', []).filter((r) => !lot.some((l) => l.u === r.u)));
      else horsLigne = true;
    }
  })().finally(() => { envoiEnCours = null; majBandeau(); if (!horsLigne && stocke.lire('g-file', []).length) vider(); });
  return envoiEnCours;
}
addEventListener('online', vider);

async function rafraichir() {
  try {
    await vider();
    majEtat(await api('/api/eleve/etat'));
    horsLigne = false;
  } catch {
    horsLigne = true;
  }
  majBandeau();
}

function deconnecter(message) {
  jeton = '';
  etat = null;
  localStorage.removeItem('g-jeton');
  localStorage.removeItem('g-etat');
  connexion(message);
}

// ---------- Utilitaires de séance ----------

const aujourdhui = () => etat?.aujourdhui ?? Math.floor((Date.now() / 1000 + 3600) / 86400);
const bilan = (id) => etat?.bilans?.[id] ?? { statut: 'nouveau', reponses: 0, taux_recent: 0, reponses_differees: 0, taux_differe: 0 };
const pct = (x) => Math.round(x * 100) + ' %';
const titreDe = async (id) => (await C.catalogue()).find((p) => p.id === id)?.titre ?? id;

/** Cartes déjà revues aujourd'hui sur cet appareil (en attendant la réponse du serveur). */
function vuesAujourdhui() {
  const v = stocke.lire('g-vues', { jour: 0, ids: [] });
  return v.jour === aujourdhui() ? new Set(v.ids) : new Set();
}
function noterVue(id) {
  const ids = vuesAujourdhui();
  ids.add(id);
  stocke.ecrire('g-vues', { jour: aujourdhui(), ids: [...ids] });
}

function cartesDues(p, nouvellesMax = 8) {
  const vues = vuesAujourdhui();
  const dues = [], nouvelles = [];
  for (const c of p.cartes) {
    if (vues.has(c.id)) continue;
    const e = etat?.cartes?.[c.id];
    if (!e) nouvelles.push(c);
    else if (e.prochaine <= aujourdhui()) dues.push(c);
  }
  return [...C.melanger(dues), ...nouvelles.slice(0, nouvellesMax)];
}

function choisirExercices(p, n, filtre = () => true) {
  const faits = new Set(etat?.faits ?? []);
  const aRevoir = new Set(etat?.a_revoir ?? []);
  const items = p.exercices.filter(filtre);
  const rates = C.melanger(items.filter((i) => aRevoir.has(i.id)));
  const neufs = C.melanger(items.filter((i) => !faits.has(i.id)));
  const autres = C.melanger(items.filter((i) => faits.has(i.id) && !aRevoir.has(i.id)));
  return [...rates.slice(0, Math.ceil(n / 2)), ...neufs, ...rates.slice(Math.ceil(n / 2)), ...autres].slice(0, n);
}

function haut(titre, retour = '#/') {
  return `<div class="fil"><a class="retour" href="${retour}">← Retour</a><span class="muet petit">${C.esc(titre)}</span></div>`;
}

// ---------- Écrans ----------

function connexion(message) {
  $('#qui').textContent = '';
  $('#sortir').classList.add('cache');
  app.innerHTML = `<section class="carte"><h1>Bonjour !</h1>
    <p>Tape le code de ta carte pour retrouver tes leçons et ta progression, sur n'importe quel appareil.</p>
    <form id="f"><label for="code">Mon code</label>
    <input class="champ code" id="code" maxlength="8" autocomplete="off" autocapitalize="characters" spellcheck="false" required>
    <button class="bouton large" style="margin-top:16px">Entrer</button></form>
    <p class="alerte ${message ? '' : 'cache'}" id="msg">${C.esc(message || '')}</p>
    <p class="muet petit" style="margin-top:16px">Ce code est personnel : ne le prête pas, sinon tes résultats seront mélangés avec ceux d'un autre.</p></section>`;
  $('#f').onsubmit = async (ev) => {
    ev.preventDefault();
    const msg = $('#msg');
    try {
      const d = await api('/api/eleve/connexion', { code: $('#code').value });
      jeton = d.jeton;
      localStorage.setItem('g-jeton', jeton);
      majEtat(d);
      location.hash = '#/';
      route();
    } catch (e) {
      msg.textContent = e.message === 'Failed to fetch' ? 'Pas de connexion au serveur.' : e.message;
      msg.classList.remove('cache');
    }
  };
}

async function accueil() {
  const points = await Promise.all(etat.points.map(C.point));
  let dues = 0;
  for (const p of points) dues += cartesDues(p, 0).length;
  const aRevoir = (etat.a_revoir || []).filter((i) => points.some((p) => p.exercices.some((e) => e.id === i))).length;
  const travail = dues + aRevoir;
  app.innerHTML = `
    <section class="carte sombre"><h2>Révision du jour</h2>
      ${points.length === 0 ? '<p class="muet">Ton professeur n\'a pas encore ouvert de point.</p>'
        : travail ? `<p>${dues} carte${dues > 1 ? 's' : ''} à revoir · ${aRevoir} exercice${aRevoir > 1 ? 's' : ''} à reprendre.</p>
          <p class="muet petit">Quelques minutes chaque jour valent mieux qu'une heure la veille du contrôle.</p>
          <a class="bouton or" href="#/revision">Commencer</a>`
        : `<p>Tout est à jour pour aujourd'hui.</p><p class="muet petit">Tu peux avancer dans un point, ou revenir demain : c'est l'espacement qui fait retenir.</p>
          <a class="bouton clair" href="#/revision">Réviser quand même</a>`}
    </section>
    <h2>Mes points de grammaire</h2>
    <div class="grille">${points.map((p) => {
      const b = bilan(p.id);
      return `<a class="point" href="#/point/${p.id}" style="text-decoration:none;color:inherit">
        <span class="num">POINT ${C.esc(p.numero)}</span><strong>${C.esc(p.titre)}</strong>
        <span><span class="statut ${b.statut}">${C.STATUTS[b.statut]}</span></span>
        <div class="barre" aria-hidden="true"><i style="width:${Math.round(b.taux_recent * 100)}%"></i></div>
        <span class="muet petit">${b.reponses ? `${pct(b.taux_recent)} de réussite récente` : 'Commence par la leçon'}</span></a>`;
    }).join('')}</div>
    <p class="muet petit" style="margin-top:16px"><b>Maîtrisé</b> veut dire : réussi aussi plusieurs jours après. Réussir juste après la leçon, c'est bien ; s'en souvenir plus tard, c'est apprendre.</p>`;
}

async function pagePoint(id) {
  const p = await C.point(id);
  const b = bilan(id);
  const dues = cartesDues(p).length;
  const chronoOuvert = b.reponses >= 10 && b.taux_recent >= 0.7;
  app.innerHTML = haut('Mes points') + `
    <section class="carte"><div class="etiquette">${C.esc(p.niveau)} · point ${C.esc(p.numero)}</div>
      <h1>${C.esc(p.titre)}</h1>
      <p><span class="statut ${b.statut}">${C.STATUTS[b.statut]}</span></p>
      ${b.reponses ? `<p class="muet petit">Réussite récente : ${pct(b.taux_recent)} (${b.reponses} réponses).
        ${b.reponses_differees ? `Réussite à distance : ${pct(b.taux_differe)} (${b.reponses_differees} réponses faites au moins 2 jours après la première fois).` : 'Reviens dans quelques jours pour mesurer ce que tu as vraiment retenu.'}</p>` : ''}
    </section>
    <div class="choix-mode">
      <a class="mode" href="#/lecon/${id}" style="text-decoration:none;color:inherit"><strong>Leçon</strong><span class="muet petit">Comprendre, avec les tests qui prouvent.</span></a>
      <a class="mode" href="#/cartes/${id}" style="text-decoration:none;color:inherit"><strong>Cartes</strong><span class="muet petit">${dues ? `${dues} à revoir` : 'Rien à revoir aujourd\'hui'}. Répondre de tête, puis vérifier.</span></a>
      <a class="mode" href="#/exercices/${id}" style="text-decoration:none;color:inherit"><strong>Exercices</strong><span class="muet petit">10 questions corrigées et expliquées.</span></a>
      ${p.exercices.some((e) => e.type === 'cible') ? `<a class="mode" href="#/chasse/${id}" style="text-decoration:none;color:inherit"><strong>Chasse aux mots</strong><span class="muet petit">Trouve tous les mots demandés dans la phrase.</span></a>` : ''}
      ${chronoOuvert ? `<a class="mode" href="#/chrono/${id}" style="text-decoration:none;color:inherit"><strong>Contre la montre</strong><span class="muet petit">60 secondes. Record : ${stocke.lire('g-record-' + id, 0)}.</span></a>`
        : `<button class="mode" disabled><strong>Contre la montre</strong><span class="muet petit">D'abord la justesse, ensuite la vitesse : s'ouvre à 70 % de réussite sur 10 réponses.</span></button>`}
    </div>`;
}

async function pageLecon(id) {
  const p = await C.point(id);
  app.innerHTML = haut(p.titre, `#/point/${id}`) + C.lecon(p) + `
    <section class="carte sombre"><h2>Vérifie-toi, sans regarder</h2>
    <p class="muet">Cinq questions, maintenant. Chercher la réponse dans sa mémoire fait plus retenir que relire.</p>
    <a class="bouton or" href="#/verifie/${id}">Je me teste</a></section>`;
  scrollTo(0, 0);
}

/**
 * Séance générique : une suite d'étapes (exercices ou cartes). Une erreur fait
 * revenir l'étape une fois en fin de séance ; seul le premier essai compte au score.
 */
function seance({ titre, retour, etapes, mode, fin }) {
  const total = etapes.length;
  const file = etapes.map((e) => ({ ...e, reprise: false }));
  const premiers = [];
  let fait = 0;

  const suivante = () => {
    const etape = file.shift();
    if (!etape) return terminer();
    const barres = Array.from({ length: total }, (_, i) => `<span class="${i < premiers.length ? (premiers[i] ? 'fait' : 'rate') : ''}"></span>`).join('');
    app.innerHTML = haut(titre, retour) + `<div class="progression" aria-label="${premiers.length} sur ${total}">${barres}</div>
      ${etape.reprise ? '<p class="info petit">On y revient : relis bien l\'explication avant de répondre.</p>' : ''}<section class="carte" id="zone"></section>`;
    const zone = $('#zone');
    const apres = (ok, ou) => {
      if (!etape.reprise) premiers.push(ok);
      if (!ok && !etape.reprise) file.push({ ...etape, reprise: true });
      fait++;
      const b = document.createElement('button');
      b.className = 'bouton large';
      b.style.marginTop = '14px';
      b.textContent = file.length ? 'Continuer' : 'Terminer';
      b.onclick = suivante;
      ou.append(b);
      b.focus();
    };
    if (etape.carte) {
      carte(zone, etape.carte, etape.point, (note) => {
        envoyer([{ u: C.uid(), i: etape.carte.id, m: 'carte', r: note, t: Math.floor(Date.now() / 1000) }]);
        noterVue(etape.carte.id);
        apres(note === 'su', zone);
      });
    } else {
      C.exercice(zone, etape.item, etape.point, (reponse, ok, ou) => {
        envoyer([{ u: C.uid(), i: etape.item.id, m: mode, r: reponse, t: Math.floor(Date.now() / 1000) }]);
        apres(ok, ou);
      });
    }
    scrollTo(0, 0);
  };

  const terminer = () => {
    const justes = premiers.filter(Boolean).length;
    const taux = total ? justes / total : 0;
    const message = taux >= 0.8
      ? 'Solide. Pour que ça tienne, reviens dans 2 ou 3 jours : réussir à distance, c\'est ça, apprendre.'
      : taux >= 0.5
        ? 'Tu progresses. Ce que tu as raté reviendra dans ta révision du jour : c\'est prévu pour.'
        : 'Bon moment pour relire la leçon, puis réessayer. Se tromper fait apprendre, à condition de lire l\'explication.';
    app.innerHTML = haut(titre, retour) + `<section class="carte"><h1>Séance terminée</h1>
      <p class="score">${justes} / ${total}</p><p class="muet">du premier coup</p><p>${message}</p>
      <div class="rangee">${fin ? `<button class="bouton" id="encore">${fin}</button>` : ''}<a class="bouton clair" href="${retour}">Retour</a></div></section>`;
    $('#encore')?.addEventListener('click', route);
    vider();
  };

  if (!total) {
    app.innerHTML = haut(titre, retour) + '<section class="carte"><p>Rien à faire ici pour le moment.</p></section>';
    return;
  }
  suivante();
}

function carte(zone, c, p, noter) {
  const e = etat?.cartes?.[c.id];
  zone.innerHTML = `<div class="flash"><div class="etiquette">${C.esc(p.titre)}</div>
    <p class="recto">${C.texte(c.recto)}</p>
    <div id="dos"><p class="muet">Réponds dans ta tête ou à voix haute, puis retourne la carte.</p>
    <button class="bouton or" id="voir">Retourner la carte</button></div></div>
    <div class="boites"><span>${e ? `boîte ${e.boite}` : 'nouvelle carte'}</span></div>`;
  $('#voir').focus();
  $('#voir').onclick = () => {
    $('#dos').innerHTML = `<p class="verso">${C.texte(c.verso)}</p>
      <p class="muet petit">Sois honnête : c'est toi que la carte entraîne.</p>
      <div class="notes"><button class="bouton su" data-n="su">Je savais</button>
      <button class="bouton hesite" data-n="hesite">J'ai hésité</button>
      <button class="bouton pas_su" data-n="pas_su">Je ne savais pas</button></div>`;
    zone.querySelectorAll('.notes button').forEach((b) => b.onclick = () => {
      zone.querySelector('.notes').remove();
      noter(b.dataset.n);
    });
  };
}

async function seanceCartes(id) {
  const p = await C.point(id);
  let cartes = cartesDues(p);
  const libres = !cartes.length;
  if (libres) cartes = C.melanger(p.cartes).slice(0, 10);
  if (libres && !location.hash.endsWith('/libre')) {
    app.innerHTML = haut(p.titre, `#/point/${id}`) + `<section class="carte"><h2>Rien à revoir aujourd'hui</h2>
      <p>Tes cartes reviendront quand ce sera utile : demain, dans 3 jours ou dans une semaine selon leur boîte.</p>
      <p class="muet petit">Les revoir maintenant ne les fera pas avancer de boîte.</p>
      <a class="bouton clair" href="#/cartes/${id}/libre">Les revoir quand même</a></section>`;
    return;
  }
  seance({ titre: p.titre + ' · cartes', retour: `#/point/${id}`, mode: 'carte', etapes: cartes.map((c) => ({ carte: c, point: p })) });
}

async function seanceExercices(id, n = 10, filtre) {
  const p = await C.point(id);
  seance({
    titre: p.titre + ' · exercices', retour: `#/point/${id}`, mode: 'exercice', fin: 'Encore une série',
    etapes: choisirExercices(p, n, filtre).map((item) => ({ item, point: p })),
  });
}

/** Révision entrelacée : cartes dues et exercices de tous les points ouverts, mélangés. */
async function revision() {
  const points = await Promise.all(etat.points.map(C.point));
  const faits = new Set(etat.faits || []);
  const aRevoir = new Set(etat.a_revoir || []);
  let cartes = [], rates = [], connus = [];
  for (const p of points) {
    cartes.push(...cartesDues(p, 2).map((c) => ({ carte: c, point: p })));
    for (const item of p.exercices) {
      if (aRevoir.has(item.id)) rates.push({ item, point: p });
      else if (faits.has(item.id)) connus.push({ item, point: p });
    }
  }
  cartes = cartes.slice(0, 15);
  rates = C.melanger(rates).slice(0, 6);
  connus = C.melanger(connus).slice(0, Math.max(0, 10 - rates.length));
  seance({ titre: 'Révision du jour', retour: '#/', mode: 'revision', etapes: C.melanger([...cartes, ...rates, ...connus]) });
}

async function chasse(id) {
  const p = await C.point(id);
  seance({
    titre: p.titre + ' · chasse aux mots', retour: `#/point/${id}`, mode: 'jeu', fin: 'Rejouer',
    etapes: C.melanger(p.exercices.filter((e) => e.type === 'cible')).slice(0, 8).map((item) => ({ item, point: p })),
  });
}

async function chrono(id) {
  const p = await C.point(id);
  const items = p.exercices.filter((e) => e.type === 'choix');
  const fin = Date.now() + 60_000;
  let score = 0, tours = 0, file = C.melanger(items), minuteur;
  app.innerHTML = haut(p.titre + ' · contre la montre', `#/point/${id}`) + `
    <section class="carte sombre rangee" style="justify-content:space-between"><span class="chrono" id="temps">60</span><span>Score : <b id="sc">0</b></span></section>
    <section class="carte" id="zone"></section>`;
  const finir = () => {
    clearInterval(minuteur);
    const record = stocke.lire('g-record-' + id, 0);
    if (score > record) stocke.ecrire('g-record-' + id, score);
    app.innerHTML = haut(p.titre, `#/point/${id}`) + `<section class="carte"><h1>Temps écoulé</h1>
      <p class="score">${score}</p><p class="muet">bonnes réponses sur ${tours}</p>
      <p>${score > record ? 'Nouveau record personnel.' : `Ton record : ${record}.`} On ne se compare qu'à soi-même.</p>
      <div class="rangee"><button class="bouton" id="encore">Rejouer</button><a class="bouton clair" href="#/point/${id}">Retour</a></div></section>`;
    $('#encore').onclick = route;
  };
  minuteur = setInterval(() => {
    const reste = Math.max(0, Math.ceil((fin - Date.now()) / 1000));
    const t = $('#temps');
    if (t) t.textContent = reste;
    if (!reste) finir();
  }, 250);
  const tour = () => {
    if (Date.now() >= fin) return;
    if (!file.length) file = C.melanger(items);
    const item = file.shift();
    C.exercice($('#zone'), item, p, (reponse, ok) => {
      tours++;
      if (ok) score++;
      $('#sc').textContent = score;
      envoyer([{ u: C.uid(), i: item.id, m: 'jeu', r: reponse, t: Math.floor(Date.now() / 1000) }]);
      setTimeout(tour, ok ? 500 : 1800);
    });
  };
  tour();
}

// ---------- Routeur ----------

async function route() {
  if (!jeton) return connexion();
  $('#sortir').classList.remove('cache');
  if (!etat) await rafraichir();
  if (!etat) {
    app.innerHTML = '<section class="carte"><p>Impossible de joindre le serveur. Vérifie ta connexion, puis recharge la page.</p></section>';
    return;
  }
  $('#qui').textContent = `${etat.eleve.nom} · ${etat.classe.nom}`;
  const [, page, id, option] = (location.hash || '#/').slice(1).split('/');
  const ouvert = (x) => etat.points.includes(x);
  if (id && !ouvert(id)) {
    location.hash = '#/';
    return;
  }
  try {
    switch (page) {
      case 'point': return await pagePoint(id);
      case 'lecon': return await pageLecon(id);
      case 'verifie': return await seanceExercices(id, 5, (i) => i.type === 'choix');
      case 'cartes': return await seanceCartes(id, option);
      case 'exercices': return await seanceExercices(id);
      case 'chasse': return await chasse(id);
      case 'chrono': return await chrono(id);
      case 'revision': return await revision();
      default: return await accueil();
    }
  } catch (e) {
    app.innerHTML = `<section class="carte"><p class="alerte">${C.esc(e.message)}</p><a class="bouton clair" href="#/">Accueil</a></section>`;
  }
}

addEventListener('hashchange', route);
$('#sortir').onclick = async () => {
  await vider();
  try { await api('/api/eleve/deconnexion', {}); } catch { /* hors connexion : le jeton sera oublié localement */ }
  deconnecter();
};
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible' && jeton) rafraichir().then(() => { if (!location.hash || location.hash === '#/') route(); });
});

if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js').catch(() => {});
route().then(() => { if (jeton) rafraichir().then(() => { if (!location.hash || location.hash === '#/') route(); }); });
