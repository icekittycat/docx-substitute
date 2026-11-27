//! JavaScript bindings for `wasm32-unknown-unknown`, exposing only XML-part substitution.

use wasm_bindgen::prelude::*;

use crate::{Value, Variables};

/// Variable table filled from JavaScript (or from Python running in Pyodide).
#[wasm_bindgen(js_name = Variables)]
#[derive(Default)]
pub struct WasmVariables {
    inner: Variables,
}

#[wasm_bindgen(js_class = Variables)]
impl WasmVariables {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a variable; `number` is `undefined`/`null` when the value is not numeric.
    pub fn set(&mut self, key: String, text: String, truthy: bool, number: Option<f64>) {
        self.inner.insert(key, Value::new(text, truthy, number));
    }
}

/// Replace `{{key}}` tokens and resolve conditional sections in the bytes of a Word XML part.
#[wasm_bindgen(js_name = substitute)]
pub fn substitute(xml: &[u8], variables: &WasmVariables) -> Vec<u8> {
    crate::substitute(xml, &variables.inner)
}
