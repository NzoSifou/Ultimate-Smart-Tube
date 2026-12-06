// Champs de saisie visibles (rectangles en px CSS de la fenêtre) et champ qui a le focus, envoyés à chaque
// changement : la vue du téléphone ouvre son clavier quand on touche un champ (ou qu'un champ prend le focus),
// le ferme quand on en sort, et choisit le bon clavier (adresse e-mail, mot de passe, chiffres).
(() => {
  if (window.top !== window) return; // coordonnées de la fenêtre principale seulement
  // Arrivée sur YouTube = mot de passe accepté : la page n'est jamais montrée (fond uni), le contrôleur est
  // prévenu tout de suite (la vue se ferme, la page de liaison affiche « Récupération… ») et récupère la session.
  if (/(^|\.)youtube\.com$/.test(location.hostname) && !/^\/signin/.test(location.pathname)) {
    const st = document.createElement('style');
    st.textContent = 'html{background:#0f0f0f!important}body{visibility:hidden!important}';
    (document.head || document.documentElement).appendChild(st);
    browser.runtime.sendMessage('yt').catch(() => {});
  }
  const NOKB = new Set(['button', 'checkbox', 'radio', 'submit', 'reset', 'file', 'image', 'range', 'color', 'hidden']);
  const editable = e => !!e && !e.disabled && !e.readOnly &&
    (e.isContentEditable || e.tagName === 'TEXTAREA' || (e.tagName === 'INPUT' && !NOKB.has((e.type || 'text').toLowerCase())));
  const kind = e => {
    const t = (e.type || '').toLowerCase(), im = (e.inputMode || '').toLowerCase();
    if (t === 'password') return 'p';
    if (t === 'email' || im === 'email' || /email|username/.test(e.autocomplete || '')) return 'e';
    if (t === 'tel' || t === 'number' || im === 'numeric' || im === 'tel' || im === 'decimal') return 'n';
    return 't';
  };
  let last = '', timer = 0;
  function snap() {
    timer = 0;
    if (!document.documentElement) return;
    const r = [];
    for (const e of document.querySelectorAll('input,textarea,[contenteditable=""],[contenteditable="true"]')) {
      if (!editable(e)) continue;
      const b = e.getBoundingClientRect();
      if (b.width < 4 || b.height < 4 || b.bottom < 0 || b.top > innerHeight || b.right < 0 || b.left > innerWidth) continue;
      const cs = getComputedStyle(e);
      if (cs.visibility === 'hidden' || cs.display === 'none') continue;
      r.push([Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height), kind(e)]);
      if (r.length >= 24) break;
    }
    const a = document.activeElement, f = document.hasFocus() && editable(a);
    const s = JSON.stringify({ f: f ? 1 : 0, t: f ? kind(a) : '', r });
    if (s !== last) {
      last = s;
      browser.runtime.sendMessage(s).catch(() => {});
    }
  }
  const soon = () => { if (!timer) timer = setTimeout(snap, 30); };
  addEventListener('focusin', soon, true);
  addEventListener('focusout', soon, true);
  addEventListener('scroll', soon, true);
  addEventListener('load', soon);
  // fenêtre réduite (clavier du téléphone ouvert) : le champ en cours reste visible, comme sur Android
  addEventListener('resize', () => {
    const a = document.activeElement;
    if (editable(a)) setTimeout(() => a.scrollIntoView({ block: 'center', inline: 'nearest' }), 60);
    soon();
  });
  setInterval(snap, 400);

  // Page de connexion Google, étape de l'adresse : si le champ contient déjà l'e-mail du compte de la TV (lien
  // « Email= »), « Suivant » est appuyé une seule fois -> on arrive directement sur le mot de passe.
  if (location.hostname === 'accounts.google.com' && /\/signin\/identifier/.test(location.pathname)) {
    browser.runtime.sendMessage('email').then(want => {
      want = (want || '').toLowerCase();
      if (!want || sessionStorage.getItem('ut-next')) return;
      let n = 0;
      const t = setInterval(() => {
        const i = document.querySelector('input[name="identifier"], input[type="email"]');
        if (++n > 50) clearInterval(t);
        if (!i || i.value.trim().toLowerCase() !== want) return;
        const b = document.querySelector('#identifierNext button, #identifierNext');
        if (!b) return;
        clearInterval(t);
        sessionStorage.setItem('ut-next', '1');
        setTimeout(() => b.click(), 300);
      }, 200);
    }).catch(() => {});
  }
})();
