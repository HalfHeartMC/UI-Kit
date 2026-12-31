use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub file: String,
    pub line: u32,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        write!(
            formatter,
            "{}:{}: {severity}: {}",
            self.file, self.line, self.message
        )
    }
}

pub trait Sink {
    fn report(&mut self, diagnostic: Diagnostic);
}

impl Sink for Vec<Diagnostic> {
    fn report(&mut self, diagnostic: Diagnostic) {
        self.push(diagnostic);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_file_line_and_message() {
        let mut sink: Vec<Diagnostic> = Vec::new();
        sink.report(Diagnostic {
            severity: Severity::Error,
            file: "hud.html".into(),
            line: 3,
            message: "unknown handler".into(),
        });
        assert_eq!(sink[0].to_string(), "hud.html:3: error: unknown handler");
    }
}
