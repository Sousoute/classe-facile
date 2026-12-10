// Outils communs à l'espace élève et au tableau de bord :
// chargement du contenu, affichage des leçons, moteur des exercices.

export const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

/** Texte du contenu : **gras** et [[mot ciblé]]. */
export function texte(s) {
  return esc(s)
    .replace(/\[\[(.+?)\]\]/g, '<mark class="cible">$1</mark>')
    .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>');
}

export function melanger(liste) {
  const a = [...liste];
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

export function uid() {
  if (globalThis.crypto?.randomUUID) return crypto.randomUUID();
  const o = new Uint8Array(16);
  crypto.getRandomValues(o);
  return [...o].map((b) => b.toString(16).padStart(2, '0')).join('');
}

const cache = new Map();
async function json(url) {
  if (!cache.has(url)) {
    cache.set(url, fetch(url).then((r) => {
      if (!r.ok) throw new Error('Contenu introuvable : ' + url);
      return r.json();
    }).catch((e) => { cache.delete(url); throw e; }));
  }
  return cache.get(url);
}
export const catalogue = () => json('/contenu/catalogue.json').then((c) => c.points);
export const point = (id) => json(`/contenu/${encodeURIComponent(id)}.json`);

export const STATUTS = {
  nouveau: 'Pas commencé',
  en_cours: 'En cours',
  fragile: 'À consolider',
  maitrise: 'Maîtrisé',
};

/** Variable CSS de la couleur d'un code (Prép → --Prep). */
const variable = (code) => '--' + String(code).normalize('NFD').replace(/[̀-ͯ]/g, '');
export function badge(code, genre = 'classe') {
  return `<span class="badge ${genre === 'fonction' ? 'fonction' : ''}" data-code="${esc(code)}" aria-hidden="true">${esc(code)}</span>`;
}

// ---------- Leçon ----------

function encadre(genre, titre, contenu, source) {
  if (!contenu) return '';
  return `<div class="encadre ${genre}"><b>${titre}</b>${texte(contenu)}${source ? `<span class="source">${esc(source)}</span>` : ''}</div>`;
}

function section(s) {
  const couleur = s.badge ? ` data-code="${esc(s.badge)}" style="--couleur: var(${variable(s.badge)})"` : '';
  let h = `<section class="carte lecon-section"${couleur}><div class="lecon-tete">`;
  if (s.badge) h += badge(s.badge, s.genre);
  h += `<div>${s.etiquette ? `<div class="etiquette">${esc(s.etiquette)}</div>` : ''}<h2>${esc(s.titre)}</h2></div></div>`;
  if (s.texte) h += `<p>${texte(s.texte)}</p>`;
  if (s.detail) h += `<p class="muet">${texte(s.detail)}</p>`;
  if (s.colonnes) {
    h += '<div class="deux">' + s.colonnes.map((c) => `<div class="encadre test"><b>${esc(c.titre)}</b>${texte(c.texte)}</div>`).join('') + '</div>';
  }
  if (s.groupes) {
    h += '<div class="deux">' + s.groupes.map((g) => `<div class="encadre exemple"><b>${esc(g.titre)}</b>
      <div class="rangee">${(g.badges || []).map((b) => badge(b, g.genre)).join('')}</div><p class="petit">${texte(g.texte)}</p></div>`).join('') + '</div>';
  }
  if (s.tableau) {
    h += '<table class="tests">' + s.tableau.map(([code, nom, test]) => `<tr><td>${badge(code)}</td><td><b>${esc(nom)}</b></td><td>${texte(test)}</td></tr>`).join('') + '</table>';
  }
  if (s.paires) {
    h += '<div class="paires">' + s.paires.map((p) => `<div class="paire"><h3>« ${esc(p.mot)} »</h3>${p.cas.map(([phrase, rep]) => `<p>${texte(phrase)}<br><b>→ ${esc(rep)}</b></p>`).join('')}</div>`).join('') + '</div>';
  }
  if (s.etapes) {
    h += '<ol class="etapes">' + s.etapes.map((e) => `<li><b>${esc(e.titre)}</b><br>${texte(e.texte)}</li>`).join('') + '</ol>';
  }
  h += encadre('test', 'Le test', s.test);
  h += encadre('exemple', 'Exemple', s.exemple, s.source);
  h += encadre('piege', 'Attention, piège', s.piege);
  if (s.source && !s.exemple) h += `<span class="source">${esc(s.source)}</span>`;
  return h + '</section>';
}

export function lecon(p) {
  const l = p.lecon;
  return `<section class="carte sombre"><div class="etiquette muet">${esc(p.niveau)} · point ${esc(p.numero)}</div>
      <h1>${esc(p.titre)}</h1><p class="muet">${esc(l.accroche || '')}</p>
      <h3>Ce que je saurai faire</h3><ol>${l.objectifs.map((o) => `<li>${texte(o)}</li>`).join('')}</ol></section>`
    + l.sections.map(section).join('')
    + `<section class="carte"><h2>Ce que je retiens</h2><ol>${l.retenir.map((r) => `<li>${texte(r)}</li>`).join('')}</ol></section>`;
}

// ---------- Exercices ----------

export function options(question, p) {
  return typeof question.options === 'string' ? p.listes[question.options] : question.options;
}

/** Même correction que le serveur. */
export function corriger(item, reponse) {
  if (item.type === 'cible') {
    const a = [...new Set(item.reponses)].sort((x, y) => x - y);
    const r = [...new Set(reponse)].sort((x, y) => x - y);
    return a.length === r.length && a.every((v, i) => v === r[i]);
  }
  return item.questions.length === reponse.length && item.questions.every((q, i) => q.reponse === reponse[i]);
}

/** Réponse lisible (tableau de bord : erreurs fréquentes). */
export function libelle(item, p, reponse) {
  if (!Array.isArray(reponse)) return String(reponse);
  if (item.type === 'cible') return reponse.length ? reponse.map((i) => `« ${item.mots[i] ?? '?'} »`).join(', ') : 'aucun mot';
  return item.questions.map((q, i) => options(q, p)[reponse[i]] ?? '?').join(' ; ');
}

export const estPonctuation = (m) => m.length > 0 && !/[\p{L}\p{N}]/u.test(m);

/**
 * Affiche un exercice dans `el`. `fini(reponse, ok)` est appelé à la validation ;
 * le retour (correction + explication) est affiché sur place.
 */
export function exercice(el, item, p, fini) {
  el.innerHTML = '';
  const corps = document.createElement('div');
  el.append(corps);
  const valider = document.createElement('button');
  valider.className = 'bouton large';
  valider.textContent = 'Valider';
  valider.disabled = true;
  let lire;

  if (item.type === 'cible') {
    corps.innerHTML = `<p class="consigne">${texte(item.consigne)}</p><p class="muet petit">Touche les mots, puis valide. Touche à nouveau pour annuler.</p>`;
    const zone = document.createElement('p');
    zone.className = 'mots';
    const choisis = new Set();
    item.mots.forEach((mot, i) => {
      if (estPonctuation(mot)) {
        zone.append(document.createTextNode(mot + ' '));
        return;
      }
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'mot';
      b.textContent = mot;
      b.dataset.i = i;
      b.setAttribute('aria-pressed', 'false');
      b.onclick = () => {
        choisis.has(i) ? choisis.delete(i) : choisis.add(i);
        b.setAttribute('aria-pressed', String(choisis.has(i)));
        valider.disabled = choisis.size === 0;
      };
      zone.append(b, document.createTextNode(' '));
    });
    corps.append(zone);
    lire = () => [...choisis].sort((a, b) => a - b);
  } else {
    if (item.phrase) corps.insertAdjacentHTML('beforeend', `<p class="phrase">${texte(item.phrase)}</p>`);
    if (item.source) corps.insertAdjacentHTML('beforeend', `<p class="source">${esc(item.source)}</p>`);
    const choix = item.questions.map(() => null);
    item.questions.forEach((q, n) => {
      const bloc = document.createElement('div');
      bloc.className = 'question';
      bloc.innerHTML = `<p>${texte(q.intitule)}</p>`;
      const grille = document.createElement('div');
      grille.className = 'options';
      grille.setAttribute('role', 'group');
      const libelles = options(q, p);
      // Une liste partagée (les 9 classes…) garde son ordre ; une liste propre est mélangée.
      const ordre = typeof q.options === 'string' ? libelles.map((_, i) => i) : melanger(libelles.map((_, i) => i));
      for (const i of ordre) {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'option';
        b.textContent = libelles[i];
        b.dataset.i = i;
        b.setAttribute('aria-pressed', 'false');
        b.onclick = () => {
          choix[n] = i;
          grille.querySelectorAll('.option').forEach((o) => o.setAttribute('aria-pressed', String(o === b)));
          valider.disabled = choix.some((c) => c === null);
        };
        grille.append(b);
      }
      bloc.append(grille);
      corps.append(bloc);
    });
    lire = () => [...choix];
  }

  const suite = document.createElement('div');
  el.append(valider, suite);
  valider.onclick = () => {
    const reponse = lire();
    const ok = corriger(item, reponse);
    valider.remove();
    // Montrer la bonne réponse : l'erreur ne doit pas rester la dernière trace en mémoire.
    if (item.type === 'cible') {
      const attendus = new Set(item.reponses);
      corps.querySelectorAll('.mot').forEach((b) => {
        const i = Number(b.dataset.i);
        b.disabled = true;
        if (attendus.has(i) && reponse.includes(i)) b.classList.add('juste');
        else if (attendus.has(i)) b.classList.add('oublie');
        else if (reponse.includes(i)) b.classList.add('fausse');
      });
    } else {
      corps.querySelectorAll('.question').forEach((bloc, n) => {
        bloc.querySelectorAll('.option').forEach((b) => {
          const i = Number(b.dataset.i);
          b.disabled = true;
          if (i === item.questions[n].reponse) b.classList.add('juste');
          else if (i === reponse[n]) b.classList.add('fausse');
        });
      });
    }
    suite.innerHTML = `<div class="retour-ex ${ok ? 'juste' : 'faux'}" role="status">
      <h3>${ok ? 'Juste.' : 'Pas encore.'}</h3><p>${texte(item.explication)}</p>
      ${!ok && item.type === 'cible' ? '<p class="petit muet">En vert : les bons mots. En pointillés : ceux qu\'il fallait aussi toucher.</p>' : ''}</div>`;
    fini(reponse, ok, suite);
    suite.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  };
}
