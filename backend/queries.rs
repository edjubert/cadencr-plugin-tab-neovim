use cadencr_tab_backend::Error;
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colors {
    pub foreground: String,
    pub background: String,
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            foreground: "#eff0f2".into(),
            background: "#131416".into(),
        }
    }
}

impl Colors {
    pub fn validate(&self) -> Result<(), Error> {
        for color in [&self.foreground, &self.background] {
            if color.len() != 7
                || !color.starts_with('#')
                || !color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(Error::invalid_params("colours must be #rrggbb"));
            }
        }
        Ok(())
    }

    fn response(&self, command: &str) -> Vec<u8> {
        let color = if command == "10" {
            &self.foreground
        } else {
            &self.background
        };
        format!(
            "\x1b]{command};rgb:{0}{0}/{1}{1}/{2}{2}\x1b\\",
            &color[1..3],
            &color[3..5],
            &color[5..7]
        )
        .into_bytes()
    }
}

/// Answer colour probes even with no visible guest. Consume them so a renderer
/// cannot send duplicate responses. Preserve every other byte, including UTF-8.
#[derive(Default)]
pub struct Queries {
    pending: Vec<u8>,
}

impl Queries {
    pub fn filter(&mut self, bytes: &[u8], colors: &Colors) -> (Vec<u8>, Vec<u8>) {
        self.pending.extend_from_slice(bytes);
        let patterns: [(&[u8], &str); 4] = [
            (b"\x1b]10;?\x07", "10"),
            (b"\x1b]11;?\x07", "11"),
            (b"\x1b]10;?\x1b\\", "10"),
            (b"\x1b]11;?\x1b\\", "11"),
        ];
        let mut output = Vec::new();
        let mut reply = Vec::new();
        let mut offset = 0;
        while offset < self.pending.len() {
            let remaining = &self.pending[offset..];
            if let Some((pattern, command)) = patterns
                .iter()
                .find(|(pattern, _)| remaining.starts_with(pattern))
            {
                reply.extend(colors.response(command));
                offset += pattern.len();
            } else if patterns
                .iter()
                .any(|(pattern, _)| pattern.starts_with(remaining))
            {
                break;
            } else {
                output.push(self.pending[offset]);
                offset += 1;
            }
        }
        self.pending.drain(..offset);
        (output, reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_queries_split_across_reads_are_answered_once_without_losing_utf8() {
        let mut queries = Queries::default();
        let colors = Colors::default();
        assert_eq!(
            queries.filter(b"\xc3\x1b]11;", &colors),
            (vec![0xc3], vec![])
        );
        let (output, reply) = queries.filter(b"?\x1b\\\xa9", &colors);
        assert_eq!(output, vec![0xa9]);
        assert_eq!(reply, b"\x1b]11;rgb:1313/1414/1616\x1b\\");
    }

    #[test]
    fn unrelated_sequences_are_not_consumed() {
        let mut queries = Queries::default();
        let data = b"\x1b[31mhello\x1b]0;title\x07";
        assert_eq!(
            queries.filter(data, &Colors::default()),
            (data.to_vec(), vec![])
        );
    }
}
