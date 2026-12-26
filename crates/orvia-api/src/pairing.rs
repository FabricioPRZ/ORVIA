use sha2::{Digest, Sha256};
use std::{
    io,
    time::{Duration, Instant},
};

const CODE_TTL: Duration = Duration::from_secs(120);
const MAX_ATTEMPTS: u8 = 5;

struct Device {
    name: String,
    token_hash: [u8; 32],
}

#[derive(Default)]
pub struct Pairing {
    code: Option<(String, Instant)>,
    attempts: u8,
    pending: Option<Device>,
    approved: Vec<Device>,
}

fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes)
}

fn hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

impl Pairing {
    pub fn new_code(&mut self) -> io::Result<()> {
        let number = u32::from_le_bytes(random()?) % 1_000_000;
        self.code = Some((format!("{number:06}"), Instant::now()));
        self.attempts = 0;
        self.pending = None;
        Ok(())
    }

    pub fn code(&self) -> Option<&str> {
        match &self.code {
            Some((code, created)) if created.elapsed() < CODE_TTL => Some(code),
            _ => None,
        }
    }

    /// Devuelve un token que no vale hasta que se acepte en la PC.
    pub fn request(&mut self, code: &str, name: &str) -> Option<String> {
        if self.code() != Some(code) {
            self.attempts = self.attempts.saturating_add(1);
            if self.attempts >= MAX_ATTEMPTS {
                self.code = None;
            }
            return None;
        }
        let token: String = random::<32>().ok()?.iter().map(|b| format!("{b:02x}")).collect();
        self.code = None;
        self.pending = Some(Device {
            name: name.trim().chars().take(40).collect(),
            token_hash: hash(&token),
        });
        Some(token)
    }

    pub fn pending_name(&self) -> Option<&str> {
        self.pending.as_ref().map(|d| d.name.as_str())
    }

    pub fn decide(&mut self, accept: bool) {
        if let Some(device) = self.pending.take() {
            if accept {
                self.approved.push(device);
            }
        }
    }

    /// `None`: token desconocido. `Some(false)`: esperando aprobación.
    pub fn is_approved(&self, token: &str) -> Option<bool> {
        let h = hash(token);
        if self.approved.iter().any(|d| d.token_hash == h) {
            return Some(true);
        }
        self.pending.as_ref().filter(|d| d.token_hash == h).map(|_| false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_code_and_approval() {
        let mut p = Pairing::default();
        p.new_code().unwrap();
        let code = p.code().unwrap().to_string();
        assert!(p.request("mal", "x").is_none());

        let token = p.request(&code, "Teléfono").unwrap();
        assert_eq!(p.is_approved(&token), Some(false));
        assert!(p.request(&code, "otro").is_none()); // un solo uso
        p.decide(true);
        assert_eq!(p.is_approved(&token), Some(true));
    }
}