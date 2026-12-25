// editor/system_clipboard.rs — what all programs copy to and paste from.
//
// The one place that touches `arboard`. A test has a clipboard of its own instead
// (`own`): several run at once, and none may change what the user has copied.

#[derive(Debug, Default)]
pub struct SystemClipboard {
    own: Option<String>,
    is_own: bool,
    /// What was copied here last, for a system without a clipboard.
    last: String,
}

impl SystemClipboard {
    /// One that nobody else sees, for a test.
    pub fn own() -> Self {
        SystemClipboard { is_own: true, ..Self::default() }
    }

    pub fn copy(&mut self, text: &str) {
        self.last = text.to_string();
        if self.is_own {
            self.own = Some(text.to_string());
        } else if let Ok(mut system) = arboard::Clipboard::new() {
            // Failing to copy out is no reason to stop: it can still be pasted here.
            let _ = system.set_text(text.to_string());
        }
    }

    /// The text there is to paste. `None` when what was copied is no text, such as a
    /// picture.
    pub fn text(&self) -> Option<String> {
        if self.is_own {
            return self.own.clone();
        }
        match arboard::Clipboard::new().and_then(|mut system| system.get_text()) {
            Ok(text) => Some(text),
            Err(arboard::Error::ContentNotAvailable) => None,
            // There is none, or another program has it open just now.
            Err(_) => Some(self.last.clone()).filter(|text| !text.is_empty()),
        }
    }
}
