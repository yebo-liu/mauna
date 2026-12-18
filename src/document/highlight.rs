//! What each stretch of source code is (a keyword, a string, …), read with
//! Sublime Text's grammars. The colours are the layout's business.

use once_cell::sync::Lazy;
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

use super::models::{DocumentElement, Token};

/// Longer code is shown in one colour, and so is what comes after this much
/// of it: reading it would hold up the file.
const LONGEST: usize = 50_000;
const MOST: usize = 400_000;

static SYNTAXES: Lazy<SyntaxSet> = Lazy::new(two_face::syntax::extra_newlines);

/// Scopes and what they are, the narrower ones first.
static KINDS: Lazy<Vec<(Scope, Token)>> = Lazy::new(|| {
    [
        ("comment", Token::Comment),
        ("constant.character.escape", Token::Number),
        ("string", Token::String),
        ("constant", Token::Number),
        ("keyword.operator", Token::Plain),
        ("keyword", Token::Keyword),
        ("storage", Token::Keyword),
        ("entity.name.function", Token::Function),
        ("support.function", Token::Function),
        ("variable.function", Token::Function),
        ("support.type.property-name", Token::Name),
        ("entity.name.tag", Token::Name),
        ("entity.other.attribute-name", Token::Name),
        ("entity.other.inherited-class", Token::Type),
        ("entity.name", Token::Type),
        ("support", Token::Type),
    ]
    .into_iter()
    .filter_map(|(name, token)| Some((Scope::new(name).ok()?, token)))
    .collect()
});

fn syntax(language: &str) -> Option<&'static SyntaxReference> {
    // Names people use that the grammars do not know.
    let token = match language.to_ascii_lowercase().as_str() {
        "fortran" => "f90",
        "shell" | "console" | "shellsession" => "sh",
        "ipython" | "python3" => "py",
        "jsonc" | "json5" => "json",
        _ => language,
    };
    SYNTAXES
        .find_syntax_by_token(token)
        .filter(|s| s.name != "Plain Text")
}

/// Fill in what the code in `elements` is: each block by the language it
/// names, the properties as YAML.
pub fn all(elements: &mut [DocumentElement]) {
    struct Block<'a> {
        text: &'a str,
        language: String,
        tokens: &'a mut Vec<(usize, Token)>,
    }
    let mut blocks: Vec<Block> = Vec::new();
    let mut properties = false;
    let mut total = 0;
    for element in elements {
        let is_properties =
            matches!(element, DocumentElement::Fold { kind, .. } if kind == "properties");
        if let DocumentElement::CodeBlock {
            text,
            language,
            tokens,
        } = element
        {
            let language = match language {
                Some(language) => language.clone(),
                None if properties => "yaml".to_string(),
                None => continue,
            };
            total += text.len();
            if total > MOST {
                break;
            }
            blocks.push(Block {
                text,
                language,
                tokens,
            });
        }
        properties = is_properties;
    }
    // Reading code takes most of the time of opening a long note.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let size = blocks.len().div_ceil(threads).max(8);
    std::thread::scope(|s| {
        for part in blocks.chunks_mut(size) {
            s.spawn(move || {
                for block in part {
                    *block.tokens = tokens(block.text, &block.language);
                }
            });
        }
    });
}

/// `text` as stretches of so many characters, or nothing when `language` is
/// not known.
pub fn tokens(text: &str, language: &str) -> Vec<(usize, Token)> {
    let Some(syntax) = syntax(language).filter(|_| text.len() <= LONGEST) else {
        return Vec::new();
    };
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut out: Vec<(usize, Token)> = Vec::new();
    let mut add = |part: &str, token: Token| {
        let n = part.chars().count();
        match out.last_mut() {
            _ if n == 0 => {}
            Some((len, last)) if *last == token => *len += n,
            _ => out.push((n, token)),
        }
    };
    for line in text.split_inclusive('\n') {
        // The grammars read lines that end.
        let ended = match line.ends_with('\n') {
            true => line.to_string(),
            false => format!("{line}\n"),
        };
        let Ok(ops) = state.parse_line(&ended, &SYNTAXES) else {
            return Vec::new();
        };
        let mut at = 0;
        for (to, op) in &ops {
            let to = (*to).min(line.len());
            add(&line[at..to.max(at)], kind(&stack));
            at = to.max(at);
            if stack.apply(op).is_err() {
                return Vec::new();
            }
        }
        add(&line[at..], kind(&stack));
    }
    out
}

/// What the innermost scope that says anything says.
fn kind(stack: &ScopeStack) -> Token {
    stack
        .scopes
        .iter()
        .rev()
        .find_map(|scope| {
            KINDS
                .iter()
                .find(|(kind, _)| kind.is_prefix_of(*scope))
                .map(|&(_, token)| token)
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(text: &str, language: &str) -> Vec<(String, Token)> {
        let mut chars = text.chars();
        tokens(text, language)
            .into_iter()
            .map(|(n, t)| (chars.by_ref().take(n).collect(), t))
            .collect()
    }

    #[test]
    fn code_is_told_apart() {
        let code = "// 说明\nfn main() { let x = \"hi\"; 42 }";
        let found = parts(code, "rust");
        let whole: String = found.iter().map(|(s, _)| s.as_str()).collect();
        assert_eq!(whole, code);
        let of = |t| -> Vec<String> {
            found
                .iter()
                .filter(|p| p.1 == t)
                .map(|p| p.0.trim().to_string())
                .collect()
        };
        assert_eq!(of(Token::Comment), ["// 说明"]);
        assert!(of(Token::Keyword).contains(&"fn".to_string()));
        assert_eq!(of(Token::String), ["\"hi\""]);
        assert_eq!(of(Token::Number), ["42"]);
        assert_eq!(of(Token::Function), ["main"]);
    }

    #[test]
    fn languages_people_write() {
        for language in [
            "python", "py", "js", "ts", "toml", "yaml", "bash", "sh", "json", "c", "cpp", "r",
            "julia", "latex", "tex", "tsx", "shell", "R", "sql", "html", "css", "diff", "matlab",
            "fortran", "go", "java",
        ] {
            assert!(syntax(language).is_some(), "{language}");
        }
        assert!(tokens("x = 1", "dataview").is_empty());
        assert!(tokens("", "rust").is_empty());
    }
}
