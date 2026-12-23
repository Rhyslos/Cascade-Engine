//! Cas code in colour, by the rules and in the colours Ledger gives `.cas`
//! files as made: the guide's examples are coloured as the page is built,
//! so it needs no script to do it. Each token becomes
//! `<span class="cas-…">`, its colour in `assets/guide.css`; the text never
//! changes ([`text_of`] gives it back).

use crate::inline::escape;

const STRUCTURE: &str = "module assembly data attach state method new init lock like update enter \
     exit event send link unlink async tween destroy test export import from all strict end single \
     private static base ability can group";
const FLOW: &str = "is then or either check when loop stop skip return quit not in by try error \
     assert wait await after every over ease first";
const TYPES: &str = "int bigInt float bool string Array Vector2 Vector3 Rotation Colour Color key \
     Grid Timer Cooldown Task Blueprint Spring Tween";
const VALUES: &str = "true false nothing delta dt self";
const MODULES: &str = "Maths Random Save Ease Json";
/// Words that are Cas's only where they do their job, and names elsewhere.
const IN_PLACE: &str = "from by over ease then when error all first strict can group";
const TWEEN_LOOP: &str = "back and forth repeat forever";
/// After these, the next name is a state's option.
const OPTION_NEXT: &str = "when update enter exit";
/// After these, the next name is a new module, event or the like.
const NAMES_NEXT: &str = "module assembly data attach event like ability can";

/// A kind of token, and so its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tk {
    /// What gives a program its shape: `module`, `init`, `end`.
    Struct,
    /// Questions, loops and waiting: `is`, `loop`, `wait`.
    Flow,
    /// The method being written: `method greet(…)`.
    Name,
    /// `int`, `Vector2`.
    Type,
    /// Text, numbers, `true`, `nothing`, `delta`.
    Value,
    /// A comment.
    Comment,
    /// Punctuation.
    Punct,
    /// Anything else.
    Plain,
    /// `state`, a state's name and its options.
    State,
    /// Modules and other names with a capital.
    Class,
    /// A number's pattern in text: the `000` in `"{gold:000}"`.
    Pattern,
}

impl Tk {
    /// Its class in the guide's style; none for plain words.
    fn class(self) -> Option<&'static str> {
        Some(match self {
            Tk::Struct => "cas-struct",
            Tk::Flow => "cas-flow",
            Tk::Name => "cas-name",
            Tk::Type => "cas-type",
            Tk::Value => "cas-value",
            Tk::Comment => "cas-comment",
            Tk::Punct => "cas-punct",
            Tk::Plain => return None,
            Tk::State => "cas-state",
            Tk::Class => "cas-class",
            Tk::Pattern => "cas-pattern",
        })
    }
}

/// Code in the guide: coloured when it's Cas, otherwise only made safe.
pub fn code(language: &str, text: &str) -> String {
    if !is_cas(language) {
        return escape(text);
    }
    let mut out = String::with_capacity(text.len() * 2);
    let mut open: Option<Tk> = None;
    for (tk, piece) in cas(text) {
        if open != Some(tk) {
            if open.is_some_and(|o| o.class().is_some()) {
                out.push_str("</span>");
            }
            if let Some(class) = tk.class() {
                out.push_str(&format!("<span class=\"{class}\">"));
            }
            open = Some(tk);
        }
        out.push_str(&escape(&piece));
    }
    if open.is_some_and(|o| o.class().is_some()) {
        out.push_str("</span>");
    }
    out
}

/// Whether a fence's word means Cas: a whole file (`cas`) or lines of one
/// (`cas part`).
pub fn is_cas(language: &str) -> bool {
    language == "cas" || language == "cas part"
}

/// The code a coloured block shows: its spans taken away and its text
/// unescaped.
pub fn text_of(html: &str) -> String {
    let mut plain = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        plain.push_str(&rest[..at]);
        let end = rest[at..].find('>').map_or(rest.len(), |e| at + e + 1);
        rest = &rest[end..];
    }
    plain.push_str(rest);
    plain
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

/// `text` as its tokens, in order, covering all of it. Two of a kind side
/// by side are one.
pub fn cas(text: &str) -> Vec<(Tk, String)> {
    let mut out: Vec<(Tk, String)> = Vec::new();
    let mut state = State::default();
    let mut add = |tk: Tk, piece: &str| match out.last_mut() {
        Some((last, words)) if *last == tk => words.push_str(piece),
        _ if piece.is_empty() => {}
        _ => out.push((tk, piece.to_string())),
    };
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            add(Tk::Plain, "\n");
        }
        state.new_line();
        let mut at = 0;
        while at < line.len() {
            let mut end = at;
            let tk = state.token(line, at, &mut end);
            // Always on by at least a letter.
            let end = end.max(at + first(&line[at..]).map_or(1, char::len_utf8));
            add(tk, &line[at..end]);
            at = end;
        }
    }
    out
}

fn first(text: &str) -> Option<char> {
    text.chars().next()
}

fn among(words: &str, word: &str) -> bool {
    words.split_whitespace().any(|w| w == word)
}

fn capital(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_uppercase())
}

/// The name `text` starts with, or nothing.
fn name(text: &str) -> &str {
    if !text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        return "";
    }
    let end = text.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    &text[..end.unwrap_or(text.len())]
}

/// Whether `text` has `word` as a word of its own.
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        !text[..at].ends_with(part) && !text[at + word.len()..].starts_with(part)
    })
}

/// What the next name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    /// A method's, after `method`.
    Method,
    /// A new module's or the like.
    Type,
    /// A state's, after the word `state`.
    State,
    /// Read already: its `[ options ]` may follow.
    Options,
}

/// Where a module's head that takes types is: `module Pool(T)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Head {
    Open,
    In,
    After,
}

/// What the colouring remembers from token to token.
#[derive(Debug, Default)]
struct State {
    depth: usize,
    def: Option<Next>,
    after_dot: bool,
    prev: String,
    /// The depth of a state's options while inside them.
    options: Option<usize>,
    option: bool,
    /// The quote a text began with, while inside it.
    text: Option<char>,
    /// For each `{ value }` open inside text, the plain braces open in it.
    holes: Vec<usize>,
    quotes: Vec<char>,
    comment: bool,
    /// The options of the states written so far.
    known: Vec<String>,
    types: Vec<String>,
    head: Option<Head>,
    body: Option<usize>,
    pattern: Option<usize>,
}

impl State {
    /// Text stays on one line; a comment over several doesn't.
    fn new_line(&mut self) {
        self.text = None;
        self.holes.clear();
        self.quotes.clear();
        self.pattern = None;
    }

    /// The token of `line` at `at`, setting where it ends.
    fn token(&mut self, line: &str, at: usize, end: &mut usize) -> Tk {
        let rest = &line[at..];
        if self.comment {
            return self.block_comment(rest, at, end);
        }
        if let Some(quote) = self.text {
            return self.text_part(rest, at, end, quote, false);
        }
        if let Some(stop) = self.pattern.take()
            && at < stop
        {
            *end = stop;
            return Tk::Pattern;
        }
        let spaces = rest.len() - rest.trim_start().len();
        if spaces > 0 {
            *end = at + spaces;
            return Tk::Plain;
        }
        if rest.starts_with("--[[") {
            self.comment = true;
            return self.block_comment(rest, at, end);
        }
        if rest.starts_with("--") {
            *end = line.len();
            return Tk::Comment;
        }
        let c = first(rest).unwrap_or(' ');
        if c == '"' || c == '\'' {
            self.text = Some(c);
            return self.text_part(rest, at, end, c, true);
        }
        let dotted = std::mem::take(&mut self.after_dot);
        let prev = std::mem::take(&mut self.prev);
        if c.is_ascii_digit() {
            *end = at + number(rest);
            return Tk::Value;
        }
        let word = name(rest);
        if !word.is_empty() {
            *end = at + word.len();
            self.prev = word.to_string();
            return self.word(word, line, at, dotted, &prev);
        }
        if let Some(two) = rest.get(..2) {
            if ["..", "??", "=>", "&&", "||"].contains(&two) {
                self.option = false;
                *end = at + 2;
                return Tk::Flow;
            }
            if ["+:", "-:", "==", "!=", "<=", ">="].contains(&two) {
                self.option = false;
                *end = at + 2;
                return Tk::Punct;
            }
        }
        *end = at + c.len_utf8();
        self.sign(c, line, at)
    }

    fn sign(&mut self, c: char, line: &str, at: usize) -> Tk {
        if c != '.' {
            self.option = false;
        }
        if c == ',' && names_options(&line[..at]) {
            self.option = true;
        }
        if c == ':' && !self.holes.is_empty() {
            if let Some((_, to)) = patterns(line).into_iter().find(|(colon, _)| *colon == at)
                && to > at + 1
            {
                self.pattern = Some(to);
            }
            return Tk::Punct;
        }
        match c {
            '{' if !self.holes.is_empty() => {
                if let Some(open) = self.holes.last_mut() {
                    *open += 1;
                }
            }
            '{' | '[' => {
                self.depth += 1;
                if c == '{' && self.head == Some(Head::After) {
                    self.head = None;
                    self.body = Some(self.depth);
                }
                if c == '[' && self.def == Some(Next::Options) && self.options.is_none() {
                    self.options = Some(self.depth);
                }
                if self.def != Some(Next::Options) {
                    self.def = None;
                }
            }
            '}' if !self.holes.is_empty() => {
                if self.holes.last() == Some(&0) {
                    // The value in the text is done: back into the text.
                    self.holes.pop();
                    self.text = Some(self.quotes.pop().unwrap_or('"'));
                } else if let Some(open) = self.holes.last_mut() {
                    *open -= 1;
                }
            }
            '}' | ']' => {
                self.depth = self.depth.saturating_sub(1);
                if self.options.is_some_and(|o| self.depth < o) {
                    self.options = None;
                    self.def = None;
                }
                if self.body.is_some_and(|b| self.depth < b) {
                    self.types.clear();
                    self.body = None;
                }
            }
            '?' => {
                self.prev = "?".to_string();
                return Tk::Flow;
            }
            '.' => self.after_dot = true,
            '(' | ')' | ';' => {
                match (c, self.head) {
                    ('(', Some(Head::Open)) => self.head = Some(Head::In),
                    (')', Some(Head::In)) => self.head = Some(Head::After),
                    (';', Some(_)) => {
                        self.head = None;
                        self.types.clear();
                    }
                    _ => {}
                }
                self.def = None;
            }
            _ => {}
        }
        Tk::Punct
    }

    /// Text up to its closing quote, a `{ value }` in it or the line's end.
    fn text_part(
        &mut self,
        rest: &str,
        at: usize,
        end: &mut usize,
        quote: char,
        opened: bool,
    ) -> Tk {
        if !opened && rest.starts_with('{') {
            self.quotes.push(quote);
            self.text = None;
            self.holes.push(0);
            *end = at + 1;
            return Tk::Punct;
        }
        let mut chars = rest.char_indices().skip(usize::from(opened));
        while let Some((n, c)) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '{' => {
                    *end = at + n;
                    return Tk::Value;
                }
                c if c == quote => {
                    self.text = None;
                    *end = at + n + 1;
                    return Tk::Value;
                }
                _ => {}
            }
        }
        *end = at + rest.len();
        Tk::Value
    }

    fn block_comment(&mut self, rest: &str, at: usize, end: &mut usize) -> Tk {
        match rest.find("]]") {
            Some(n) => {
                *end = at + n + 2;
                self.comment = false;
            }
            None => *end = at + rest.len(),
        }
        Tk::Comment
    }

    fn word(&mut self, w: &str, line: &str, at: usize, dotted: bool, prev: &str) -> Tk {
        let before = &line[..at];
        let after = &line[at + w.len()..];
        let next = after.trim_start();
        // `word:` but not `word::`.
        let colon = next.starts_with(':') && !next.starts_with("::");
        let linking = {
            let line = line.trim_start();
            let line = line.strip_prefix("export").map_or(line, str::trim_start);
            ["link", "unlink"].contains(&name(line))
        };
        if dotted {
            if w == "state" {
                return Tk::State;
            }
            if name_before_dot(before) == "Ease" && next.starts_with('(') {
                return Tk::Plain;
            }
            return match capital(w) {
                _ if self.option => Tk::State,
                true if !linking => Tk::State,
                true => Tk::Class,
                false => Tk::Plain,
            };
        }
        if self.option {
            self.option = false;
            return Tk::State;
        }
        if self.options.is_some_and(|o| self.depth >= o) {
            if !self.known.iter().any(|k| k == w) {
                self.known.push(w.to_string());
            }
            return Tk::State;
        }
        if w == "state" {
            self.def = (!next.starts_with(':')).then_some(Next::State);
            return Tk::State;
        }
        if self.def == Some(Next::State) {
            self.def = Some(Next::Options);
            return Tk::State;
        }
        let structure = among(STRUCTURE, w);
        if self.head == Some(Head::In) && self.def != Some(Next::Type) && !structure {
            self.types.push(w.to_string());
            return Tk::Type;
        }
        if !structure && self.types.iter().any(|t| t == w) {
            return Tk::Type;
        }
        if among(IN_PLACE, w) && !in_place(w, before, after, prev) {
            if self.def == Some(Next::Method) && next.starts_with('(') {
                self.def = None;
                return Tk::Name;
            }
            return Tk::Plain;
        }
        if among(TWEEN_LOOP, w) && tween_loop(w, before, after, prev) {
            return Tk::Flow;
        }
        if among(VALUES, w) {
            return Tk::Value;
        }
        if among(FLOW, w) {
            if among(OPTION_NEXT, w) && (w != "when" || when_options(after)) {
                self.option = true;
            }
            return Tk::Flow;
        }
        if structure {
            if among(OPTION_NEXT, w) {
                self.option = true;
            }
            self.def = if w == "method" {
                Some(Next::Method)
            } else {
                among(NAMES_NEXT, w).then_some(Next::Type)
            };
            return Tk::Struct;
        }
        if w == "key" && colon {
            return Tk::Plain;
        }
        if among(TYPES, w) {
            return Tk::Type;
        }
        if among(MODULES, w) {
            return Tk::Class;
        }
        if self.def == Some(Next::Type) {
            if prev == "module" && next.starts_with('(') {
                self.head = Some(Head::Open);
                self.types.clear();
                self.body = None;
            }
            self.def = None;
            return Tk::Class;
        }
        if capital(w) {
            let chosen = !linking && colon;
            let shared = has_word(before, "is") && before.contains("is?") && next.starts_with(',');
            let known = self.known.iter().any(|k| k == w) && !linking && !next.starts_with('(');
            return if chosen || shared || known {
                Tk::State
            } else {
                Tk::Class
            };
        }
        if self.def == Some(Next::Method) && next.starts_with('(') {
            self.def = None;
            return Tk::Name;
        }
        Tk::Plain
    }
}

/// How long the number `text` starts with is: `12`, `0.5`, but `3` of `3..9`.
fn number(text: &str) -> usize {
    let digits = |t: &str| t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let whole = digits(text);
    match text[whole..].strip_prefix('.').map(digits) {
        Some(part) if part > 0 => whole + 1 + part,
        _ => whole,
    }
}

/// `Ease` in `Ease.`.
fn name_before_dot(before: &str) -> &str {
    let Some(before) = before.trim_end().strip_suffix('.') else {
        return "";
    };
    let before = before.trim_end();
    let start = before.rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    &before[start.map_or(0, |at| at + 1)..]
}

/// Whether `before` ends in a `when` naming options so far:
/// `when Calm, Busy`.
fn names_options(before: &str) -> bool {
    let Some(at) = before.rfind("when") else {
        return false;
    };
    let starts = before[..at].trim_end();
    let names = &before[at + 4..];
    (starts.is_empty() || starts.ends_with(['{', ';', '}']))
        && names.starts_with(char::is_whitespace)
        && options(names)
}

/// Whether `text` is options' names with commas between.
fn options(text: &str) -> bool {
    text.split(',').all(|one| {
        let one = one.trim();
        capital(one)
            && one
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
    })
}

/// Whether what follows a `when` is options and then its block, rather
/// than a value or a question.
fn when_options(after: &str) -> bool {
    if !after.starts_with(char::is_whitespace) {
        return false;
    }
    let end = after.find('{').into_iter().chain(after.find("=>")).min();
    options(&after[..end.unwrap_or(after.len())])
}

/// Whether a word Cas keeps for one place is in that place here.
fn in_place(w: &str, before: &str, after: &str, prev: &str) -> bool {
    let next = after.trim_start();
    let named = next.starts_with([':', '.', '(', ')', ',', ';']);
    let quote = next.starts_with(['"', '\'']);
    match w {
        "from" | "group" => quote,
        "by" => before.contains("..") && !named,
        "over" | "ease" => has_word(before, "tween") && !named,
        "then" => prev == "?",
        "when" => when_in_place(before, after),
        "error" => {
            let text = next.strip_prefix('(').map(str::trim_start).map(name);
            text == Some("string") || next.starts_with(['{', ';'])
        }
        "all" => {
            prev == "await"
                || (prev == "import" && name(next) == "from")
                || (prev == "export" && next.starts_with(';'))
        }
        "first" => prev == "await",
        "strict" => before.trim().is_empty() && next.starts_with(';'),
        "can" => after.starts_with(char::is_whitespace) && capital(next),
        _ => true,
    }
}

/// Whether `when` starts a case of a `check`, rather than being a name.
fn when_in_place(before: &str, after: &str) -> bool {
    let before = before.trim_end();
    if !(before.is_empty() || before.ends_with(['{', ';', '}'])) {
        return false;
    }
    if after.starts_with('(') {
        let line = after.split(';').next().unwrap_or("");
        return line.contains("=>") || line.trim_end().ends_with('{');
    }
    let next = after.trim_start();
    let named = next.starts_with([':', '.', ';', ',', ')', ']', '[', '|', '?'])
        || ["+:", "-:", "*:", "/:", "!="]
            .iter()
            .any(|s| next.starts_with(s))
        || (next.starts_with('=') && !next.starts_with("=>"));
    !named
}

/// Whether one of a looping tween's words is doing its job: after the
/// `over` of a `tween`.
fn tween_loop(w: &str, before: &str, after: &str, prev: &str) -> bool {
    let line = before.rsplit(';').next().unwrap_or("");
    let over = line
        .find("tween")
        .is_some_and(|at| has_word(&line[at..], "tween") && has_word(&line[at..], "over"));
    if !over || ["over", "ease", "repeat"].contains(&prev) {
        return false;
    }
    let next = after.trim_start();
    let next_word = name(next);
    match w {
        "back" => next_word == "and" && name(next[next_word.len()..].trim_start()) == "forth",
        "and" => prev == "back" && next_word == "forth",
        "forth" => prev == "and",
        "repeat" => {
            !(next.is_empty()
                || next.starts_with([':', '.', ',', ';', ')', ']'])
                || ["+:", "-:", "*:", "/:"].iter().any(|s| next.starts_with(s)))
        }
        _ => next.is_empty() || next.starts_with([';', ')', ',']),
    }
}

/// The number patterns on a line, `"{gold:000}"`: each one's `:` and where
/// it ends. It's the last `:` in a text's braces, outside brackets and
/// texts, with no `?` before it.
fn patterns(line: &str) -> Vec<(usize, usize)> {
    enum Open {
        Text(u8),
        Hole {
            round: i32,
            brace: i32,
            colon: Option<usize>,
            question: Option<usize>,
        },
    }
    let s = line.as_bytes();
    let mut out = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if let Some(Open::Text(quote)) = stack.last() {
            match c {
                b'\\' => i += 1,
                c if c == *quote => {
                    stack.pop();
                }
                b'{' => stack.push(Open::Hole {
                    round: 0,
                    brace: 0,
                    colon: None,
                    question: None,
                }),
                _ => {}
            }
            i += 1;
            continue;
        }
        if c == b'-' && s.get(i + 1) == Some(&b'-') {
            match line[i..].starts_with("--[[").then(|| line[i..].find("]]")) {
                Some(Some(end)) => {
                    i += end + 2;
                    continue;
                }
                _ => break,
            }
        }
        if c == b'"' || c == b'\'' {
            stack.push(Open::Text(c));
            i += 1;
            continue;
        }
        let mut done = None;
        if let Some(Open::Hole {
            round,
            brace,
            colon,
            question,
        }) = stack.last_mut()
        {
            match c {
                b'(' | b'[' => *round += 1,
                b')' | b']' => *round -= 1,
                b'{' => *brace += 1,
                b'}' if *brace > 0 => *brace -= 1,
                b'}' => done = Some((*colon, *question)),
                b'?' if *round == 0 && *brace == 0 && question.is_none() => *question = Some(i),
                b':' if *round == 0
                    && *brace == 0
                    && !(i > 0 && b"-+*/:".contains(&s[i - 1]))
                    && s.get(i + 1) != Some(&b':') =>
                {
                    *colon = Some(i);
                }
                _ => {}
            }
        }
        if let Some((colon, question)) = done {
            stack.pop();
            if let Some(colon) = colon
                && question.is_none_or(|q| q > colon)
            {
                out.push((colon, i));
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
#[path = "colour_tests.rs"]
mod tests;
