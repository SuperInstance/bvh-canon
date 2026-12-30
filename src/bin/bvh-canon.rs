//! The command line face of the crate: a digest, a canonical form,
//! and a batch mode the differential fuzzer drives.
//!
//! The batch mode exists so that a hundred thousand mutated files can be
//! read by one process instead of two hundred thousand. It reads one
//! mutation per line and writes one result per line.

use std::io::{self, BufRead, Write};
use std::panic;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("digest") => cmd_digest(&args[1..]),
        Some("canonical") => cmd_canonical(&args[1..]),
        Some("tree") => cmd_tree(&args[1..]),
        Some("batch") => cmd_batch(&args[1..]),
        Some("help") | None => {
            usage();
            0
        }
        Some(other) => {
            eprintln!("unknown command {other:?}");
            usage();
            2
        }
    };
    std::process::exit(code);
}

fn usage() {
    eprintln!("usage:");
    eprintln!("  bvh-canon digest <file>      print the digest of the canonical form");
    eprintln!("  bvh-canon canonical <file>   print the canonical form");
    eprintln!("  bvh-canon tree <file>        print the canonical form of the hierarchy");
    eprintln!("  bvh-canon batch <base>       read mutations on stdin, one per line");
}

fn read_file(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{path}: {e}"))
}

fn cmd_digest(args: &[String]) -> i32 {
    if args.len() != 1 {
        eprintln!("usage: bvh-canon digest <file>");
        return 2;
    }
    let bytes = match read_file(&args[0]) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    match bvh_canon::parse(&bytes) {
        Ok(file) => {
            println!("{}", file.digest_hex());
            0
        }
        Err(error) => {
            eprintln!("ERR {}: {}", error.code(), error);
            1
        }
    }
}

fn cmd_canonical(args: &[String]) -> i32 {
    if args.len() != 1 {
        eprintln!("usage: bvh-canon canonical <file>");
        return 2;
    }
    let bytes = match read_file(&args[0]) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    match bvh_canon::parse(&bytes) {
        Ok(file) => {
            print!("{}", file.canonical_json());
            println!();
            0
        }
        Err(error) => {
            eprintln!("ERR {}: {}", error.code(), error);
            1
        }
    }
}

fn cmd_tree(args: &[String]) -> i32 {
    if args.len() != 1 {
        eprintln!("usage: bvh-canon tree <file>");
        return 2;
    }
    let bytes = match read_file(&args[0]) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    match bvh_canon::parse(&bytes) {
        Ok(file) => {
            print!("{}", file.canonical_tree_json());
            println!();
            0
        }
        Err(error) => {
            eprintln!("ERR {}: {}", error.code(), error);
            1
        }
    }
}

/// Read mutations from stdin, one per line, and report what the reader
/// made of each one.
fn cmd_batch(args: &[String]) -> i32 {
    if args.len() != 1 {
        eprintln!("usage: bvh-canon batch <base>");
        return 2;
    }
    let base = match read_file(&args[0]) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    // A panic is reported, not hidden: the campaign counts it as a kill.
    panic::set_hook(Box::new(|_| {}));
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        let line = line.trim_end_matches('\r').to_string();
        match apply_ops(&base, &line) {
            Some(bytes) => {
                let outcome = panic::catch_unwind(panic::AssertUnwindSafe(|| {
                    bvh_canon::parse(&bytes).map(|file| file.digest_hex())
                }));
                match outcome {
                    Ok(Ok(digest)) => {
                        let _ = writeln!(out, "OK {}", digest);
                    }
                    Ok(Err(error)) => {
                        let _ = writeln!(out, "ERR {}", error.code());
                    }
                    Err(_) => {
                        let _ = writeln!(out, "CRASH panic");
                    }
                }
            }
            None => {
                let _ = writeln!(out, "ERR E_OP");
            }
        }
    }
    0
}

/// Apply one mutation line to a base file.
///
/// The mutation language is described in `SPEC.md` section 7. It is
/// harness glue, shared with the oracle so that both readers are shown the
/// same bytes; it is not part of the parser.
pub fn apply_ops(base: &[u8], line: &str) -> Option<Vec<u8>> {
    let mut buffer = base.to_vec();
    for op in line.split(',') {
        let op = op.trim();
        if op.is_empty() {
            continue;
        }
        let (kind, args) = op.split_at(1);
        let parts: Vec<&str> = args.split(':').collect();
        match kind {
            "f" => {
                let pos = parse_usize(parts.first().copied()?)?;
                if buffer.is_empty() {
                    continue;
                }
                let index = pos % buffer.len();
                buffer[index] ^= 0xff;
            }
            "s" => {
                let pos = parse_usize(parts.first().copied()?)?;
                let byte = parse_hex_byte(parts.get(1).copied()?)?;
                if buffer.is_empty() {
                    continue;
                }
                let index = pos % buffer.len();
                buffer[index] = byte;
            }
            "i" => {
                let pos = parse_usize(parts.first().copied()?)?;
                let bytes = parse_hex(parts.get(1).copied()?)?;
                let index = if buffer.is_empty() {
                    0
                } else {
                    pos % buffer.len()
                };
                buffer.splice(index..index, bytes.iter().copied());
            }
            "d" => {
                let pos = parse_usize(parts.first().copied()?)?;
                let count = parse_usize(parts.get(1).copied()?)?;
                if buffer.is_empty() {
                    continue;
                }
                let index = pos % buffer.len();
                let count = count % (buffer.len() - index + 1);
                buffer.drain(index..index + count);
            }
            "r" => {
                let pos = parse_usize(parts.first().copied()?)?;
                let count = parse_usize(parts.get(1).copied()?)?;
                let bytes = parse_hex(parts.get(2).copied()?)?;
                if buffer.is_empty() {
                    continue;
                }
                let index = pos % buffer.len();
                let count = count % (buffer.len() - index + 1);
                buffer.splice(index..index + count, bytes.iter().copied());
            }
            "t" => {
                let count = parse_usize(parts.first().copied()?)?;
                let count = count % (buffer.len() + 1);
                buffer.truncate(count);
            }
            _ => return None,
        }
    }
    Some(buffer)
}

fn parse_usize(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn parse_hex_byte(text: &str) -> Option<u8> {
    let bytes = parse_hex(text)?;
    if bytes.len() != 1 {
        return None;
    }
    Some(bytes[0])
}

fn parse_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    for pair in bytes.chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}
