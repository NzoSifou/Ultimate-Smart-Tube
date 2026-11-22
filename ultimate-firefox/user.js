// Préférences de l'instance Ultimate Firefox (réécrites à chaque démarrage).
user_pref("intl.locale.requested", "fr");
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.startup.page", 1);
user_pref("browser.startup.homepage", "https://www.youtube.com/");
user_pref("browser.sessionstore.resume_from_crash", false);
user_pref("browser.tabs.warnOnClose", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("trailhead.firstrun.didSeeAboutWelcome", true);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("datareporting.healthreport.uploadEnabled", false);
user_pref("toolkit.telemetry.enabled", false);
user_pref("app.update.enabled", false);
user_pref("app.shield.optoutstudies.enabled", false);
// la session doit survivre : jamais d'effacement des cookies à la fermeture
user_pref("privacy.sanitize.sanitizeOnShutdown", false);
user_pref("network.cookie.lifetimePolicy", 0);
// pas de lecture automatique (moins de processeur ; YouTube reste ouvert pour garder la session en vie)
user_pref("media.autoplay.default", 5);
user_pref("media.autoplay.blocking_policy", 2);
user_pref("signon.rememberSignons", false);
// pas de cache disque : profil temporaire minuscule, effacé après la connexion
user_pref("browser.cache.disk.enable", false);
user_pref("browser.cache.memory.capacity", 65536);
user_pref("browser.sessionhistory.max_total_viewers", 0);
