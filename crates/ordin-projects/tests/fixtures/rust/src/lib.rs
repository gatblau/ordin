//! The Rust fixture of the C-33 spike: a library with no problems.

/// The line a greeting prints.
pub fn greeting(name: &str) -> String {
    format!("hello, {name}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn greets() {
        assert_eq!(super::greeting("world"), "hello, world");
    }
}
