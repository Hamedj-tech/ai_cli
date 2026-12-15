#[derive(Debug, PartialEq)]
pub struct Route {
    pub provider: &'static str,
    pub model: &'static str,
    pub effort: &'static str,
    pub reason: &'static str,
}

pub fn pick_route(prompt: &str, has_gemini_key: bool) -> Route {
    let p = prompt.to_lowercase();

    let hard_words = [
        "architecture",
        "algorithme",
        "optimise",
        "optimisation",
        "refacto",
        "refactor",
        "securite",
        "sécurité",
        "audit",
        "demontre",
        "démontre",
        "equation",
        "équation",
        "matrice",
        "preuve",
        "complexe",
        "compare",
        "benchmark",
        "concois",
        "conçois",
    ];
    if p.len() > 220 || hard_words.iter().any(|w| p.contains(w)) {
        return Route {
            provider: "Antigravity",
            model: "Claude Opus 5.5",
            effort: "High",
            reason: "raisonnement avance",
        };
    }

    let code_words = [
        "code",
        "bug",
        "erreur",
        "error",
        "corrige",
        "fix",
        "fonction ",
        "script",
        "rust",
        "python",
        "html",
        "css",
        "javascript",
        "sql",
        "java",
        "c++",
        "cargo",
        "git",
        "fichier",
        "cree ",
        "crée ",
        "modifie",
        "lis ",
        "test",
        "compile",
        " api",
        "json",
        "jeu ",
        "site web",
        "programme",
        "terminal",
        "commande",
    ];
    if code_words.iter().any(|w| p.contains(w)) {
        return Route {
            provider: "Antigravity",
            model: "Claude Sonnet 5.5",
            effort: "Medium",
            reason: "code & dev",
        };
    }


    let write_words = [
        "redige",
        "rédige",
        "ecris",
        "écris",
        "mail",
        "lettre",
        "rapport",
        "resume",
        "résume",
        "presentation",
        "présentation",
        "slide",
        "mon cv",
        "texte",
        "reformule",
    ];
    if write_words.iter().any(|w| p.contains(w)) {
        return Route {
            provider: "Antigravity",
            model: "Claude Sonnet 5.5",
            effort: "Low",
            reason: "redaction",
        };
    }


    let quick_words = [
        "salut",
        "bonjour",
        "hello",
        "coucou",
        "salam",
        "ca va",
        "ça va",
        "merci",
        "traduis",
        "capitale",
        "combien",
        "qui est",
        "c'est quoi",
        "c quoi",
        "defini",
        "défini",
    ];
    if p.len() <= 40 && quick_words.iter().any(|w| p.contains(w)) {
        if has_gemini_key {
            return Route {
                provider: "Gemini API",
                model: "gemini-3.5-flash-lite",
                effort: "Off",
                reason: "micro-question rapide",
            };
        }
        return Route {
            provider: "Antigravity",
            model: "Gemini 4 Neon",
            effort: "Low",
            reason: "micro-question rapide",
        };
    }

    Route {
        provider: "Antigravity",
        model: "Gemini 4 Neon",
        effort: "Medium",
        reason: "polyvalent",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_route_hard() {
        let r = pick_route("Compare l'architecture de Rust et Python", true);
        assert_eq!(r.model, "Claude Opus 5.5");
        assert_eq!(r.effort, "High");
    }

    #[test]
    fn test_route_code() {
        let r = pick_route("Corrige ce bug dans Cargo.toml", true);
        assert_eq!(r.model, "Claude Sonnet 5.5");
        assert_eq!(r.effort, "Medium");
    }

    #[test]
    fn test_route_writing() {
        let r = pick_route("Redige un mail pro pour un stage", true);
        assert_eq!(r.model, "Claude Sonnet 5.5");
        assert_eq!(r.effort, "Low");
    }

    #[test]
    fn test_route_quick() {
        let r = pick_route("Salut ca va ?", true);
        assert_eq!(r.provider, "Gemini API");
        assert_eq!(r.model, "gemini-3.5-flash-lite");
    }

    #[test]
    fn test_route_default() {
        let r = pick_route("Explique moi comment fonctionne Internet", true);
        assert_eq!(r.provider, "Antigravity");
        assert_eq!(r.model, "Gemini 4 Neon");
        assert_eq!(r.effort, "Medium");
    }
}
