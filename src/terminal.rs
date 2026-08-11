use std::io::{self, BufRead, IsTerminal, Write};

use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalCapabilities {
    pub stdin: bool,
    pub stdout: bool,
    pub stderr: bool,
}

impl TerminalCapabilities {
    pub const fn all_interactive(self) -> bool {
        self.stdin && self.stdout && self.stderr
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalFailure;

pub struct VisibleLine {
    text: Zeroizing<String>,
    terminated: bool,
}

impl VisibleLine {
    pub fn new(mut text: String, terminated: bool) -> Self {
        if terminated && text.ends_with('\n') {
            text.pop();
            if text.ends_with('\r') {
                text.pop();
            }
        }
        Self {
            text: Zeroizing::new(text),
            terminated,
        }
    }

    pub fn is_exact_reveal(&self) -> bool {
        self.terminated && self.text.as_str() == "REVEAL"
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

pub trait Terminal {
    fn capabilities(&self) -> TerminalCapabilities;
    fn write_stdout(&mut self, text: &str) -> Result<(), TerminalFailure>;
    fn write_stderr(&mut self, text: &str) -> Result<(), TerminalFailure>;
    fn flush_stdout(&mut self) -> Result<(), TerminalFailure>;
    fn read_hidden(&mut self) -> Result<Zeroizing<String>, TerminalFailure>;
    fn read_visible_line(&mut self) -> Result<VisibleLine, TerminalFailure>;
}

pub struct ProductionTerminal;

impl Terminal for ProductionTerminal {
    fn capabilities(&self) -> TerminalCapabilities {
        TerminalCapabilities {
            stdin: io::stdin().is_terminal(),
            stdout: io::stdout().is_terminal(),
            stderr: io::stderr().is_terminal(),
        }
    }

    fn write_stdout(&mut self, text: &str) -> Result<(), TerminalFailure> {
        let stdout = io::stdout();
        let mut output = stdout.lock();
        output
            .write_all(text.as_bytes())
            .map_err(|_| TerminalFailure)
    }

    fn write_stderr(&mut self, text: &str) -> Result<(), TerminalFailure> {
        let stderr = io::stderr();
        let mut output = stderr.lock();
        output
            .write_all(text.as_bytes())
            .map_err(|_| TerminalFailure)
    }

    fn flush_stdout(&mut self) -> Result<(), TerminalFailure> {
        io::stdout().lock().flush().map_err(|_| TerminalFailure)
    }

    fn read_hidden(&mut self) -> Result<Zeroizing<String>, TerminalFailure> {
        rpassword::read_password()
            .map(Zeroizing::new)
            .map_err(|_| TerminalFailure)
    }

    fn read_visible_line(&mut self) -> Result<VisibleLine, TerminalFailure> {
        let mut text = String::new();
        let bytes_read = io::stdin()
            .lock()
            .read_line(&mut text)
            .map_err(|_| TerminalFailure)?;
        let terminated = bytes_read != 0 && text.ends_with('\n');
        Ok(VisibleLine::new(text, terminated))
    }
}
