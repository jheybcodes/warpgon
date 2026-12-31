use macroquad::prelude::*;
use std::collections::HashMap;

// loads images once and hands them out by name
pub struct Assets {
    textures: HashMap<String, Texture2D>,
}

impl Assets {
    pub fn new() -> Self {
        Self { textures: HashMap::new() }
    }

    pub async fn load_texture(&mut self, name: &str, path: &str) -> Result<(), macroquad::Error> {
        let texture = load_texture(path).await?;
        texture.set_filter(FilterMode::Nearest); // keeps pixel art sharp
        self.textures.insert(name.to_string(), texture);
        Ok(())
    }

    // the same, from a file's contents that are already in memory
    pub fn add_texture(&mut self, name: &str, bytes: &[u8]) -> Result<Image, String> {
        let image = Image::from_file_with_format(bytes, None).map_err(|error| error.to_string())?;
        let texture = Texture2D::from_image(&image);
        texture.set_filter(FilterMode::Nearest);
        self.textures.insert(name.to_string(), texture);
        Ok(image)
    }

    pub fn remove(&mut self, name: &str) {
        self.textures.remove(name);
    }

    // smooth suits detailed art, not smooth keeps pixel art sharp
    pub fn set_smooth(&self, smooth: bool) {
        let filter = if smooth { FilterMode::Linear } else { FilterMode::Nearest };
        for texture in self.textures.values() {
            texture.set_filter(filter);
        }
    }

    // cloning a texture is cheap: it's a handle, not a copy of the image
    pub fn texture(&self, name: &str) -> Option<Texture2D> {
        self.textures.get(name).cloned()
    }
}
