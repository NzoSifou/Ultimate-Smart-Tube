// Relais vers le contrôleur (même conteneur) : il met l'état à disposition de la vue du téléphone.
// UT_TOK (cfg.js) : jeton de la connexion, écrit par le contrôleur pour chaque Firefox.
browser.runtime.onMessage.addListener(m => {
  // e-mail du compte de la TV (pour passer l'étape de l'adresse sur la page de Google)
  if (m === 'email') return Promise.resolve(typeof UT_EMAIL === 'string' ? UT_EMAIL : '');
  if (m === 'yt') return fetch('http://127.0.0.1:47899/yt?s=' + encodeURIComponent(UT_TOK), { method: 'POST' }).catch(() => {});
  fetch('http://127.0.0.1:47899/kb?s=' + encodeURIComponent(UT_TOK), { method: 'POST', body: m }).catch(() => {});
});
