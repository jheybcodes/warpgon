use macroquad::audio::{PlaySoundParams, Sound, load_sound, load_sound_from_bytes, play_sound, stop_sound};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

// loads sounds once and plays them by name
pub struct Audio {
    sounds: HashMap<String, Sound>,
}

impl Audio {
    pub fn new() -> Self {
        Self { sounds: HashMap::new() }
    }

    pub async fn load(&mut self, name: &str, path: &str) -> Result<(), macroquad::Error> {
        let sound = load_sound(path).await?;
        self.sounds.insert(name.to_string(), sound);
        Ok(())
    }

    // the same, from a file's contents that are already in memory
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        if !bytes.starts_with(b"RIFF") && !bytes.starts_with(b"OggS") {
            return Err("only WAV and OGG sounds are supported".to_string());
        }
        // the sound library panics on files it can't read, so catch that
        let loaded = catch_unwind(AssertUnwindSafe(|| {
            let loading = pin!(load_sound_from_bytes(bytes));
            loading.poll(&mut Context::from_waker(Waker::noop()))
        }));
        match loaded {
            Ok(Poll::Ready(Ok(sound))) => {
                self.sounds.insert(name.to_string(), sound);
                Ok(())
            }
            _ => Err("this sound file can't be read".to_string()),
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.stop(name);
        self.sounds.remove(name);
    }

    pub fn has(&self, name: &str) -> bool {
        self.sounds.contains_key(name)
    }

    pub fn stop_all(&self) {
        for sound in self.sounds.values() {
            stop_sound(sound);
        }
    }

    // volume goes from 0.0 to 1.0
    pub fn play(&self, name: &str, volume: f32) {
        self.start(name, volume, false);
    }

    // like play, but repeats until stopped
    pub fn play_music(&self, name: &str, volume: f32) {
        self.start(name, volume, true);
    }

    pub fn stop(&self, name: &str) {
        if let Some(sound) = self.sounds.get(name) {
            stop_sound(sound);
        }
    }

    fn start(&self, name: &str, volume: f32, looped: bool) {
        if let Some(sound) = self.sounds.get(name) {
            play_sound(sound, PlaySoundParams { looped, volume });
        }
    }
}
