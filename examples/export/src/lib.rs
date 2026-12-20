//! Optional staff export. The host passes only the rows it has authorized.
use suitemod_platform_core::{Extension, Module};

pub fn registration() -> Extension {
    Extension::new("staff", Module::new("export").requires("reports"))
}

/// Format the demo's fictional staff records for CSV.
pub fn csv<'a>(records: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut output = String::from("Name,Team\r\n");
    for (name, team) in records {
        for (field, separator) in [(name, ","), (team, "\r\n")] {
            output.push('"');
            output.push_str(&field.replace('"', "\"\""));
            output.push('"');
            output.push_str(separator);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_the_example_fields() {
        assert_eq!(
            csv([("Ellis, Sam", "Books \"A\"")]),
            "Name,Team\r\n\"Ellis, Sam\",\"Books \"\"A\"\"\"\r\n"
        );
    }
}
