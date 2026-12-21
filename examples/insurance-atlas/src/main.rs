#[cfg(not(target_arch = "wasm32"))]
fn main() {
    insurance_atlas_app::native();
}

#[cfg(target_arch = "wasm32")]
fn main() {}
