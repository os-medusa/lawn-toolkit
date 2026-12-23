// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use std::io::{self, Write};
#[derive(Clone, Default, Debug)]
pub struct CommandLineOption {
    pub names: Vec<String>,
    pub description: String,
    pub value_name: String,
    pub default_values: Vec<String>,
}
impl CommandLineOption {
    pub fn new<I: IntoIterator<Item = S>, S: Into<String>>(
        names: I,
        description: &str,
        value_name: &str,
        default: &str,
    ) -> Self {
        Self {
            names: names.into_iter().map(Into::into).collect(),
            description: description.into(),
            value_name: value_name.into(),
            default_values: if default.is_empty() {
                vec![]
            } else {
                vec![default.into()]
            },
        }
    }
}
#[derive(Default)]
pub struct CommandLineParser {
    description: String,
    version: String,
    program: String,
    options: Vec<CommandLineOption>,
    positional_help: Vec<(String, String, String)>,
    values: Vec<Vec<String>>,
    set: Vec<bool>,
    positional: Vec<String>,
    error: String,
    help: Option<usize>,
    version_index: Option<usize>,
}
impl CommandLineParser {
    pub fn set_application_description(&mut self, v: impl Into<String>) {
        self.description = v.into()
    }
    pub fn set_application_version(&mut self, v: impl Into<String>) {
        self.version = v.into()
    }
    pub fn add_help_option(&mut self) {
        if self.add_option(CommandLineOption::new(
            ["h", "help"],
            "Displays help on command line options.",
            "",
            "",
        )) {
            self.help = Some(self.options.len() - 1)
        }
    }
    pub fn add_version_option(&mut self) {
        if self.add_option(CommandLineOption::new(
            ["v", "version"],
            "Displays version information.",
            "",
            "",
        )) {
            self.version_index = Some(self.options.len() - 1)
        }
    }
    fn find(&self, name: &str) -> Option<usize> {
        self.options
            .iter()
            .position(|o| o.names.iter().any(|s| s == name))
    }
    pub fn add_option(&mut self, o: CommandLineOption) -> bool {
        if o.names.is_empty()
            || o.names
                .iter()
                .any(|n| n.is_empty() || n.starts_with('-') || self.find(n).is_some())
        {
            return false;
        }
        self.options.push(o);
        true
    }
    pub fn add_positional_argument(&mut self, name: &str, desc: &str, syntax: &str) {
        self.positional_help.push((
            name.into(),
            desc.into(),
            if syntax.is_empty() { name } else { syntax }.into(),
        ))
    }
    pub fn parse<S: AsRef<str>>(&mut self, arguments: &[S]) -> bool {
        self.values = vec![vec![]; self.options.len()];
        self.set = vec![false; self.options.len()];
        self.positional.clear();
        self.error.clear();
        self.program = arguments
            .first()
            .map(|s| s.as_ref().rsplit('/').next().unwrap_or_default())
            .unwrap_or_default()
            .to_owned();
        let mut ended = false;
        let mut args = arguments.iter().skip(1).map(AsRef::as_ref);
        while let Some(a) = args.next() {
            if ended || a.len() < 2 || !a.starts_with('-') {
                self.positional.push(a.into());
                continue;
            }
            if a == "--" {
                ended = true;
                continue;
            }
            let long = a.starts_with("--");
            let (n, value) = if long {
                a[2..]
                    .split_once('=')
                    .map(|(k, v)| (k, Some(v)))
                    .unwrap_or((&a[2..], None))
            } else {
                let rest = &a[1..];
                let (i, _) = rest.char_indices().nth(1).unwrap_or((rest.len(), ' '));
                (&rest[..i], rest.get(i..).filter(|s| !s.is_empty()))
            };
            let Some(i) = self.find(n) else {
                self.error = format!("Unknown option '{n}'.");
                return false;
            };
            self.set[i] = true;
            if self.options[i].value_name.is_empty() {
                if let Some(v) = value {
                    if long {
                        self.error = format!("Unexpected value after '--{n}'.");
                        return false;
                    }
                    for ch in v.chars() {
                        let c = ch.to_string();
                        if let Some(i) = self.find(&c)
                            && self.options[i].value_name.is_empty()
                        {
                            self.set[i] = true
                        } else {
                            self.error = format!("Unknown option '{c}'.");
                            return false;
                        }
                    }
                }
            } else if let Some(v) = value.or_else(|| args.next()) {
                self.values[i].push(v.into())
            } else {
                self.error = format!("Missing value after '{a}'.");
                return false;
            }
        }
        true
    }
    pub fn process<S: AsRef<str>>(&mut self, arguments: &[S]) {
        if !self.parse(arguments) {
            eprintln!("{}", self.error);
            if self.help.is_some() {
                eprintln!("Try '{} --help' for more information.", self.program)
            }
            std::process::exit(1)
        }
        if self.help.is_some_and(|i| self.set[i]) {
            self.show_help(0)
        }
        if self.version_index.is_some_and(|i| self.set[i]) {
            self.show_version()
        }
    }
    pub fn is_set(&self, k: &str) -> bool {
        self.find(k)
            .and_then(|i| self.set.get(i))
            .copied()
            .unwrap_or(false)
    }
    pub fn values(&self, k: &str) -> &[String] {
        let Some(i) = self.find(k) else { return &[] };
        self.values
            .get(i)
            .filter(|v| !v.is_empty())
            .unwrap_or(&self.options[i].default_values)
    }
    pub fn value(&self, k: &str) -> &str {
        self.values(k).last().map_or("", String::as_str)
    }
    pub fn positional_arguments(&self) -> &[String] {
        &self.positional
    }
    pub fn error_text(&self) -> &str {
        &self.error
    }
    pub fn program_name(&self) -> &str {
        &self.program
    }
    pub fn help_text(&self) -> String {
        let mut s = format!("Usage: {}", self.program);
        if !self.options.is_empty() {
            s.push_str(" [options]")
        }
        for (_, _, syntax) in &self.positional_help {
            s.push(' ');
            s += syntax
        }
        s.push('\n');
        if !self.description.is_empty() {
            s += &self.description;
            s.push('\n')
        }
        let rows: Vec<_> = self
            .options
            .iter()
            .map(|o| {
                let mut names = o
                    .names
                    .iter()
                    .map(|n| format!("{}{n}", if n.len() == 1 { "-" } else { "--" }))
                    .collect::<Vec<_>>()
                    .join(", ");
                if !o.value_name.is_empty() {
                    names += &format!(" <{}>", o.value_name)
                }
                let mut d = o.description.clone();
                if let Some(v) = o.default_values.first() {
                    d += &format!(" [default: {v}]")
                }
                (names, d)
            })
            .collect();
        let width = rows
            .iter()
            .map(|r| r.0.len())
            .chain(self.positional_help.iter().map(|p| p.0.len()))
            .max()
            .unwrap_or(0);
        let row = |s: &mut String, l: &str, r: &str| {
            *s += "  ";
            *s += l;
            *s += &" ".repeat(width - l.len() + 2);
            *s += r;
            s.push('\n')
        };
        if !rows.is_empty() {
            s += "\nOptions:\n";
            for (l, r) in rows {
                row(&mut s, &l, &r)
            }
        }
        if !self.positional_help.is_empty() {
            s += "\nArguments:\n";
            for (l, r, _) in &self.positional_help {
                row(&mut s, l, r)
            }
        }
        s
    }
    pub fn show_help(&self, code: i32) -> ! {
        print!("{}", self.help_text());
        let _ = io::stdout().flush();
        std::process::exit(code)
    }
    pub fn show_version(&self) -> ! {
        println!("{} {}", self.program, self.version);
        let _ = io::stdout().flush();
        std::process::exit(0)
    }
}
