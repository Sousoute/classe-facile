// Tableau de bord enseignant : classes, codes élèves, points ouverts,
// suivi de la maîtrise et erreurs les plus fréquentes.

import * as C from './commun.js';

const $ = (s) => document.querySelector(s);
const app = $('#app');
let jeton = sessionStorage.getItem('g-prof') || '';
let donnees = { classes: [], eleves: [] };
let classeId = Number(sessionStorage.getItem('g-classe')) || 0;
let onglet = 'suivi';

async function api(chemin, corps) {
  const r = await fetch(chemin, {
    method: corps ? 'POST' : 'GET',
    headers: { 'Content-Type': 'application/json', ...(jeton ? { Authorization: 'Bearer ' + jeton } : {}) },
    body: corps ? JSON.stringify(corps) : undefined,
  });
  const d = await r.json().catch(() => ({}));
  if (r.status === 401 && chemin !== '/api/prof/connexion') {
    jeton = '';
    sessionStorage.removeItem('g-prof');
    connexion(d.erreur);
    throw new Error(d.erreur);
  }
  if (!r.ok) throw new Error(d.erreur || 'Erreur du serveur.');
  return d;
}

const pct = (x) => Math.round(x * 100) + ' %';
const date = (t) => t ? new Date(t * 1000).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' }) : '—';
const classe = () => donnees.classes.find((c) => c.id === classeId);

function connexion(message) {
  $('#sortir').classList.add('cache');
  $('#mdp').classList.add('cache');
  app.innerHTML = `<section class="carte" style="max-width:440px;margin:30px auto"><h1>Tableau de bord</h1>
    <form id="f"><label for="m">Mot de passe enseignant</label><input class="champ" id="m" type="password" autocomplete="current-password" required>
    <button class="bouton large" style="margin-top:16px">Se connecter</button></form>
    <p class="alerte ${message ? '' : 'cache'}" id="msg">${C.esc(message || '')}</p></section>`;
  $('#m').focus();
  $('#f').onsubmit = async (e) => {
    e.preventDefault();
    try {
      jeton = (await api('/api/prof/connexion', { mot_de_passe: $('#m').value })).jeton;
      sessionStorage.setItem('g-prof', jeton);
      demarrer();
    } catch (err) {
      $('#msg').textContent = err.message;
      $('#msg').classList.remove('cache');
    }
  };
}

async function charger() {
  donnees = await api('/api/prof/classes');
  if (!classe()) classeId = donnees.classes[0]?.id || 0;
  sessionStorage.setItem('g-classe', classeId);
}

async function demarrer() {
  $('#sortir').classList.remove('cache');
  $('#mdp').classList.remove('cache');
  await charger();
  afficher();
}

function afficher() {
  const c = classe();
  app.innerHTML = `<div class="rangee" style="margin-bottom:6px">
      ${donnees.classes.length ? `<select class="champ" id="classe" style="max-width:280px" aria-label="Classe">
        ${donnees.classes.map((k) => `<option value="${k.id}" ${k.id === classeId ? 'selected' : ''}>${C.esc(k.nom)} (${k.niveau})</option>`).join('')}</select>` : ''}
      <button class="bouton clair fixe" id="nouvelle">+ Nouvelle classe</button></div>
    ${c ? `<div class="onglets" role="tablist">
      ${[['suivi', 'Suivi'], ['erreurs', 'Erreurs fréquentes'], ['eleves', 'Élèves et codes'], ['points', 'Points ouverts']].map(([k, t]) =>
        `<button class="onglet" role="tab" data-o="${k}" aria-selected="${k === onglet}">${t}</button>`).join('')}</div><div id="vue"></div>`
      : '<section class="carte"><h2>Bienvenue</h2><p>Créez une première classe pour commencer : vous y ajouterez vos élèves, puis vous ouvrirez les points de grammaire au fil de votre progression.</p></section>'}`;
  $('#classe')?.addEventListener('change', (e) => { classeId = Number(e.target.value); sessionStorage.setItem('g-classe', classeId); afficher(); });
  $('#nouvelle').onclick = nouvelleClasse;
  app.querySelectorAll('.onglet').forEach((b) => b.onclick = () => { onglet = b.dataset.o; afficher(); });
  if (!c) return;
  ({ suivi, erreurs, eleves, points })[onglet]().catch((e) => { $('#vue').innerHTML = `<p class="alerte">${C.esc(e.message)}</p>`; });
}

function dialogue(html, brancher) {
  const d = document.createElement('div');
  d.className = 'dialogue';
  d.innerHTML = `<div class="carte" role="dialog" aria-modal="true">${html}</div>`;
  document.body.append(d);
  const fermer = () => d.remove();
  d.addEventListener('click', (e) => { if (e.target === d) fermer(); });
  d.addEventListener('keydown', (e) => { if (e.key === 'Escape') fermer(); });
  brancher(d, fermer);
  d.querySelector('input, textarea, select, button')?.focus();
}

function nouvelleClasse() {
  dialogue(`<h2>Nouvelle classe</h2><form><label for="n">Nom</label><input class="champ" id="n" maxlength="40" placeholder="ex. 6e B" required>
    <label for="niv">Niveau</label><select class="champ" id="niv"><option>6e</option><option>5e</option><option>4e</option><option>3e</option></select>
    <p class="alerte cache" id="err"></p><div class="rangee" style="margin-top:16px"><button class="bouton">Créer</button><button type="button" class="bouton clair" id="ann">Annuler</button></div></form>`,
  (d, fermer) => {
    d.querySelector('#ann').onclick = fermer;
    d.querySelector('form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        const r = await api('/api/prof/classes', { nom: d.querySelector('#n').value, niveau: d.querySelector('#niv').value });
        classeId = r.id;
        onglet = 'eleves';
        fermer();
        await charger();
        afficher();
      } catch (err) { d.querySelector('#err').textContent = err.message; d.querySelector('#err').classList.remove('cache'); }
    };
  });
}

// ---------- Suivi ----------

async function suivi() {
  const s = await api('/api/prof/suivi?classe=' + classeId);
  const cat = await C.catalogue();
  const c = classe();
  const ouverts = s.points.filter((p) => c.points_ouverts.includes(p));
  const vue = $('#vue');
  if (!ouverts.length) {
    vue.innerHTML = '<section class="carte"><p>Aucun point n\'est ouvert pour cette classe. Ouvrez-en un dans l\'onglet « Points ouverts ».</p></section>';
    return;
  }
  if (!s.eleves.length) {
    vue.innerHTML = '<section class="carte"><p>Pas encore d\'élèves : ajoutez-les dans l\'onglet « Élèves et codes ».</p></section>';
    return;
  }
  const titre = (id) => cat.find((p) => p.id === id);
  const lignes = s.eleves.map((e) => `<tr><td><b>${C.esc(e.nom)}</b></td>
    ${ouverts.map((p) => {
      const b = e.bilans[p];
      return `<td class="cellule" title="${b.reponses} réponses · récente ${pct(b.taux_recent)} · à distance ${b.reponses_differees ? pct(b.taux_differe) + ' sur ' + b.reponses_differees : '—'}">
        <span class="statut ${b.statut}">${C.STATUTS[b.statut]}</span>${b.reponses ? `<small>${pct(b.taux_recent)} · ${b.reponses} rép.</small>` : ''}</td>`;
    }).join('')}
    <td class="cellule">${e.jours_actifs_7j} j</td><td class="cellule">${e.cartes_dues}</td><td>${date(e.derniere)}</td></tr>`).join('');
  const resume = ouverts.map((p) => {
    const n = { nouveau: 0, en_cours: 0, fragile: 0, maitrise: 0 };
    s.eleves.forEach((e) => n[e.bilans[p].statut]++);
    return `<div class="encadre exemple"><b>${C.esc(titre(p)?.numero)} · ${C.esc(titre(p)?.titre)}</b>
      <span class="statut maitrise">${n.maitrise} maîtrisé</span> <span class="statut en_cours">${n.en_cours} en cours</span>
      <span class="statut fragile">${n.fragile} à consolider</span> <span class="statut nouveau">${n.nouveau} pas commencé</span></div>`;
  }).join('');
  vue.innerHTML = `<div class="grille" style="margin-bottom:14px">${resume}</div>
    <section class="carte defile"><table class="suivi"><thead><tr><th>Élève</th>
      ${ouverts.map((p) => `<th>${C.esc(titre(p)?.numero)}<br>${C.esc(titre(p)?.titre)}</th>`).join('')}
      <th>Jours actifs<br>(7 derniers)</th><th>Cartes<br>en retard</th><th>Dernière<br>activité</th></tr></thead><tbody>${lignes}</tbody></table>
    <div class="legende"><span class="statut maitrise">Maîtrisé</span> 10 réponses ou plus, 85 % de réussite récente et 80 % de réussite sur au moins 5 réponses différées (2 jours ou plus après la première rencontre de l'exercice).
      <span class="statut fragile">À consolider</span> moins de 60 % sur les 20 dernières réponses.</div>
    <div class="rangee" style="margin-top:14px"><button class="bouton clair" id="csv">Exporter en CSV</button></div></section>`;
  $('#csv').onclick = () => {
    const entete = ['Élève', ...ouverts.flatMap((p) => [`${p} statut`, `${p} réussite récente`, `${p} réussite différée`, `${p} réponses`]), 'Jours actifs (7 j)', 'Dernière activité'];
    const rangs = s.eleves.map((e) => [e.nom, ...ouverts.flatMap((p) => {
      const b = e.bilans[p];
      return [C.STATUTS[b.statut], pct(b.taux_recent), b.reponses_differees ? pct(b.taux_differe) : '', b.reponses];
    }), e.jours_actifs_7j, date(e.derniere)]);
    const csv = [entete, ...rangs].map((r) => r.map((v) => `"${String(v).replace(/"/g, '""')}"`).join(';')).join('\r\n');
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob(['﻿' + csv], { type: 'text/csv;charset=utf-8' }));
    a.download = `grammaire-${c.nom}.csv`;
    a.click();
  };
}

// ---------- Erreurs fréquentes ----------

async function erreurs() {
  const s = await api('/api/prof/suivi?classe=' + classeId);
  const vue = $('#vue');
  const items = s.items.filter((i) => i.reussite < 0.75 && i.erreurs.length);
  if (!items.length) {
    vue.innerHTML = '<section class="carte"><p>Pas encore assez de réponses (il en faut au moins 3 par exercice), ou aucun exercice sous 75 % de réussite.</p></section>';
    return;
  }
  const contenus = new Map();
  for (const id of new Set(items.map((i) => i.point).filter(Boolean))) contenus.set(id, await C.point(id));
  vue.innerHTML = `<p class="muet">Les exercices les moins réussis de la classe, avec les mauvaises réponses les plus données. Une même erreur répétée révèle une conception à reprendre en classe, pas un oubli.</p>`
    + items.slice(0, 25).map((stat) => {
      const p = contenus.get(stat.point);
      const item = p?.exercices.find((e) => e.id === stat.id);
      if (!item) return '';
      const enonce = item.type === 'cible' ? `<p class="consigne">${C.texte(item.consigne)}</p><p class="phrase">${C.esc(item.mots.join(' '))}</p>` : `<p class="phrase">${C.texte(item.phrase)}</p>`;
      return `<section class="carte erreur-item"><div class="rangee" style="justify-content:space-between"><span class="etiquette">${C.esc(p.titre)}</span>
        <span class="statut ${stat.reussite < 0.5 ? 'fragile' : 'en_cours'}">${pct(stat.reussite)} de réussite · ${stat.reponses} réponses</span></div>
        ${enonce}<p><b>Attendu :</b> ${C.esc(C.libelle(item, p, item.type === 'cible' ? item.reponses : item.questions.map((q) => q.reponse)))}</p>
        <ul>${stat.erreurs.map((e) => `<li>${e.nombre} × ${C.esc(C.libelle(item, p, e.reponse))}</li>`).join('')}</ul></section>`;
    }).join('');
}

// ---------- Élèves ----------

async function eleves() {
  const liste = donnees.eleves.filter((e) => e.classe === classeId);
  const c = classe();
  $('#vue').innerHTML = `<section class="carte"><h2>Ajouter des élèves</h2>
      <p class="muet petit">Un élève par ligne. Pour limiter les données personnelles, le prénom et l'initiale du nom suffisent (« Léa M. »).</p>
      <textarea class="champ" id="noms" placeholder="Léa M.&#10;Noah B."></textarea>
      <div class="rangee" style="margin-top:10px"><button class="bouton" id="ajouter">Ajouter</button></div></section>
    <section class="carte"><div class="rangee" style="justify-content:space-between"><h2>${liste.length} élève${liste.length > 1 ? 's' : ''}</h2>
      ${liste.length ? '<button class="bouton clair" id="imprimer">Imprimer les cartes de connexion</button>' : ''}</div>
      ${liste.map((e) => `<div class="ligne-eleve"><span class="nom">${C.esc(e.nom)}</span><span class="code-eleve">${C.esc(e.code)}</span>
        <span class="petit muet">${e.connecte ? 'connecté' : 'jamais connecté'}</span>
        <button class="bouton clair" data-code="${e.id}">Nouveau code</button><button class="bouton danger" data-suppr="${e.id}">Supprimer</button></div>`).join('')}
    </section>
    <section class="carte"><h2>Classe</h2><div class="rangee"><button class="bouton clair" id="renommer">Renommer</button>
      <button class="bouton danger" id="suppr-classe">Supprimer la classe et toutes ses données</button></div></section>`;
  $('#ajouter').onclick = async () => {
    const noms = $('#noms').value.split('\n').map((n) => n.trim()).filter(Boolean);
    if (!noms.length) return;
    await api('/api/prof/eleves', { classe: classeId, noms });
    await charger();
    afficher();
  };
  $('#imprimer')?.addEventListener('click', () => {
    $('#planche').innerHTML = liste.map((e) => `<div class="carte-code"><div><b>Grammaire</b> · ${C.esc(c.nom)}</div>
      <div style="font-size:16pt;margin-top:6px">${C.esc(e.nom)}</div><div class="c">${C.esc(e.code)}</div>
      <div>Adresse : ${C.esc(location.host)}</div><div style="font-size:9pt;margin-top:6px">Ce code est personnel. Ne le prête pas.</div></div>`).join('');
    print();
  });
  $('#vue').querySelectorAll('[data-code]').forEach((b) => b.onclick = async () => {
    const e = liste.find((x) => x.id === Number(b.dataset.code));
    if (!confirm(`Donner un nouveau code à ${e.nom} ? L'ancien ne marchera plus et ses appareils seront déconnectés. Sa progression est conservée.`)) return;
    await api('/api/prof/eleve/code', { id: e.id });
    await charger();
    afficher();
  });
  $('#vue').querySelectorAll('[data-suppr]').forEach((b) => b.onclick = async () => {
    const e = liste.find((x) => x.id === Number(b.dataset.suppr));
    if (!confirm(`Supprimer ${e.nom} et TOUTES ses réponses ? C'est définitif.`)) return;
    await api('/api/prof/eleve/supprimer', { id: e.id });
    await charger();
    afficher();
  });
  $('#renommer').onclick = async () => {
    const nom = prompt('Nouveau nom de la classe :', c.nom);
    if (!nom) return;
    await api('/api/prof/classe', { id: classeId, nom });
    await charger();
    afficher();
  };
  $('#suppr-classe').onclick = async () => {
    if (prompt(`Tapez le nom de la classe (« ${c.nom} ») pour la supprimer avec ses élèves et toutes leurs réponses.`) !== c.nom) return;
    await api('/api/prof/classe/supprimer', { id: classeId });
    classeId = 0;
    await charger();
    afficher();
  };
}

// ---------- Points ouverts ----------

async function points() {
  const c = classe();
  const cat = (await C.catalogue()).filter((p) => p.niveau === c.niveau);
  $('#vue').innerHTML = `<section class="carte"><h2>Points ouverts aux ${C.esc(c.nom)}</h2>
    <p class="muet petit">Ouvrez un point quand il a été vu en classe. Les élèves ne voient que les points ouverts ; leurs révisions mélangent tous ces points.</p>
    ${cat.length ? cat.map((p) => `<label class="case"><input type="checkbox" value="${p.id}" ${c.points_ouverts.includes(p.id) ? 'checked' : ''} ${p.disponible ? '' : 'disabled'}>
      <span><b>${C.esc(p.numero)}</b> · ${C.esc(p.titre)} ${p.disponible ? '' : '<span class="muet petit">(contenu à venir)</span>'}</span></label>`).join('')
      : '<p>Aucun point n\'est encore prévu pour ce niveau.</p>'}
    <p class="muet petit" id="ok" role="status"></p></section>`;
  $('#vue').querySelectorAll('input[type=checkbox]').forEach((b) => b.onchange = async () => {
    const choisis = [...$('#vue').querySelectorAll('input:checked')].map((x) => x.value);
    await api('/api/prof/classe', { id: classeId, points_ouverts: choisis });
    await charger();
    $('#ok').textContent = 'Enregistré.';
  });
}

$('#sortir').onclick = () => { jeton = ''; sessionStorage.removeItem('g-prof'); connexion(); };
$('#mdp').onclick = () => dialogue(`<h2>Changer le mot de passe</h2><form>
    <label for="a">Mot de passe actuel</label><input class="champ" id="a" type="password" autocomplete="current-password" required>
    <label for="n">Nouveau (10 caractères au moins)</label><input class="champ" id="n" type="password" autocomplete="new-password" minlength="10" required>
    <p class="alerte cache" id="err"></p><div class="rangee" style="margin-top:16px"><button class="bouton">Changer</button><button type="button" class="bouton clair" id="ann">Annuler</button></div></form>`,
  (d, fermer) => {
    d.querySelector('#ann').onclick = fermer;
    d.querySelector('form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        await api('/api/prof/mot-de-passe', { ancien: d.querySelector('#a').value, nouveau: d.querySelector('#n').value });
        fermer();
        jeton = '';
        sessionStorage.removeItem('g-prof');
        connexion('Mot de passe changé : reconnectez-vous.');
      } catch (err) { d.querySelector('#err').textContent = err.message; d.querySelector('#err').classList.remove('cache'); }
    };
  });

if (jeton) demarrer().catch(() => {}); else connexion();
