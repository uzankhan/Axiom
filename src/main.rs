use clap::{Parser, Subcommand};
use colored::*;
use reqwest::Client;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::error::Error;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
// (Baaki imports waise hi rahenge)

#[derive(Debug, PartialEq, Eq, Clone)]
enum AstNode {
    Intent {
        name: String,
        requires: Vec<String>,
        body: Vec<AstNode>,
    },
    FunctionCall {
        name: String,
        args: Vec<AstNode>,
    },
    Return(Box<AstNode>),
    Bring(String),
    StringLiteral(String),
    NumberLiteral(String),
    BinaryOp {
        left: Box<AstNode>,
        op: String,
        right: Box<AstNode>,
    },
    VarDecl {
        name: String,
        value: Box<AstNode>,
    },
    Assign {
        name: String,
        value: Box<AstNode>,
    },
    VarUsage(String),
    While {
        condition: Box<AstNode>,
        body: Vec<AstNode>,
    },
    When {
        condition: Box<AstNode>,
        body: Vec<AstNode>,
        otherwise: Option<Vec<AstNode>>,
    },
    Repeat {
        count: String,
        body: Vec<AstNode>,
    },
    ListLiteral(Vec<AstNode>),
    RepeatOver {
        item_name: String,
        list: Box<AstNode>,
        body: Vec<AstNode>,
    },
    Action {
        name: String,
        params: Vec<String>,
        body: Vec<AstNode>,
    },
    Attempt {
        try_body: Vec<AstNode>,
        catch_body: Vec<AstNode>,
        error_var: String,
    },
    Parallel(Vec<AstNode>),
    Retry {
        count: String,
        body: Vec<AstNode>,
    },
}

// THE INTENT LEDGER: Cryptographic Execution History
struct IntentLedger {
    previous_hash: String,
    history: Vec<String>,
}

impl IntentLedger {
    fn new() -> Self {
        Self {
            previous_hash: String::from(
                "0000000000000000000000000000000000000000000000000000000000000000",
            ),
            history: Vec::new(),
        }
    }

    fn log_action(&mut self, action: &str, details: &str) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        // Merkle Hash Formula: Hash(Previous_Hash + Action + Details + Timestamp)
        let mut hasher = Sha256::new();
        hasher.update(format!(
            "{}{}{}{}",
            self.previous_hash, action, details, timestamp
        ));
        let current_hash = hex::encode(hasher.finalize());

        let record = format!(
            "[Ledger] Hash: 0x{}... | Action: {} | Details: {}",
            &current_hash[0..8], // Sirf pehle 8 characters dikhane ke liye
            action,
            details
        );

        self.history.push(record);
        self.previous_hash = current_hash;
    }
}
#[derive(Parser)]
#[command(
    name = "axiom",
    version,
    about = "Axiom - AI-Native Programming Language",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Execute an Axiom source file
    Run {
        /// File path to execute
        #[arg(default_value = "main.ax")]
        file: String,
    },
    /// Initialize a new boilerplate main.ax file
    Init,
    /// Initialize a new Axiom project
    New { name: String },
    /// Compile Axiom code into machine binary
    Weave,
    /// Run the Xerith Lexer to analyze Axiom code
    Xerith,
    /// Build the Abstract Syntax Tree (AST)
    Parse,
    /// Ignite the Axiom Virtual Machine (JIT Execution)
    Ignite,
    /// Generate a JSON capability manifest for the Axiom file
    Manifest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Identifier(String),
    Number(String),
    String(String),
    Symbol(char),
}

impl Token {
    fn display(&self) -> String {
        match self {
            Self::Identifier(value) => format!("IDENTIFIER({value})"),
            Self::Number(value) => format!("NUMBER({value})"),
            Self::String(value) => format!("STRING(\"{value}\")"),
            Self::Symbol(value) => format!("SYMBOL({value})"),
        }
    }
}

async fn call_groq(
    prompt: &str,
    explain: bool,
    custom_persona: Option<String>,
    history: Option<Vec<serde_json::Value>>,
) -> Result<String, Box<dyn Error>> {
    let api_key = std::env::var("GROQ_API_KEY").map_err(|error| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "GROQ_API_KEY is unavailable to this process. Set it in the current PowerShell session or restart VS Code after saving the User variable. ({})",
                error
            ),
        )
    })?;
    let client = Client::new();

    let mut sys_prompt = custom_persona.unwrap_or_else(|| {
        "You are a secure AI assistant inside Axiom. Keep answers short and professional."
            .to_owned()
    });
    if explain {
        sys_prompt.push_str(" You MUST provide your final answer first, followed by '--- REASONING ---' and then a step-by-step explanation of WHY you reached that conclusion.");
    }

    let mut messages = vec![json!({"role": "system", "content": sys_prompt})];
    if let Some(history) = history {
        messages.extend(history);
    }
    messages.push(json!({"role": "user", "content": prompt}));

    let body = json!({
        "model": "openai/gpt-oss-20b",
        "messages": messages
    });

    let res = client
        .post("https://api.groq.com/openai/v1/chat/completions")
        .header("Authorization", format!("Bearer {}", api_key.trim()))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    if !res.status().is_success() {
        let err_text = res.text().await.unwrap_or_default();
        return Err(format!("Groq API Error: {}", err_text).into());
    }

    let json_res: serde_json::Value = res.json().await?;

    if let Some(text) = json_res["choices"][0]["message"]["content"].as_str() {
        Ok(text.trim().to_string())
    } else {
        Ok("AI Error: Could not parse response".to_string())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Run { file }) => run_axiom_file(&file).await?,
        Some(Commands::Init) => init_axiom_project()?,
        Some(Commands::New { name }) => create_project(&name)?,
        Some(Commands::Weave) => weave()?,
        Some(Commands::Xerith) => xerith()?,
        Some(Commands::Parse) => parse_file()?,
        Some(Commands::Ignite) => run_axiom_file("main.ax").await?,
        Some(Commands::Manifest) => manifest()?,
        None => run_axiom_file("main.ax").await?,
    }
    Ok(())
}

async fn run_axiom_file(file_path: &str) -> Result<(), Box<dyn Error>> {
    let start_time = std::time::Instant::now();

    println!("{}", format!("[1/2] Parsing {file_path}...").cyan());

    let source = match std::fs::read_to_string(file_path) {
        Ok(content) => content,
        Err(error) => {
            eprintln!("{}", format!("Error: Could not read file '{}': {}", file_path, error).red().bold());
            std::process::exit(1);
        }
    };

    let tokens = match tokenize(&source) {
        Ok(tokens) => tokens,
        Err(msg) => {
            eprintln!("{}", format!("Syntax Error: {msg}").red().bold());
            std::process::exit(1);
        }
    };

    let ast = match parse_tokens(&tokens) {
        Ok(ast) => ast,
        Err(msg) => {
            eprintln!("{}", format!("Syntax Error: {msg}").red().bold());
            std::process::exit(1);
        }
    };

    let intent_count = ast.iter().filter(|node| matches!(node, AstNode::Intent { .. })).count();

    println!("{}", format!("[2/2] Executing {} intents...", intent_count).cyan());

    let cap_content =
        std::fs::read_to_string("capabilities.json").unwrap_or_else(|_| "{}".to_string());
    let granted_caps: HashMap<String, Vec<String>> = serde_json::from_str(&cap_content).unwrap_or_default();

    let mut executed = false;
    let mut ledger = IntentLedger::new();
    let mut variables: HashMap<String, String> = HashMap::new();
    let mut actions: HashMap<String, (Vec<String>, Vec<AstNode>)> = HashMap::new();

    for node in &ast {
        if let AstNode::Intent {
            name,
            requires,
            body,
        } = node
        {
            let empty_vec = Vec::new();
            let allowed_caps = granted_caps.get(name).unwrap_or(&empty_vec);

            for req in requires {
                if !allowed_caps.contains(req) {
                    eprintln!(
                        "{}",
                        format!(
                            "[Kernel] Security Alert: Intent '{}' requires capability '{}' but it is NOT GRANTED!",
                            name, req
                        )
                        .red()
                        .bold()
                    );
                    eprintln!(
                        "{}",
                        "Compilation aborted due to missing permissions.".red()
                    );
                    std::process::exit(1);
                }
            }

            ledger.log_action("INTENT_START", name);

            let _ = execute_block(
                body,
                &mut variables,
                &mut actions,
                &mut ledger,
                &mut executed,
            )
            .await?;
            ledger.log_action("INTENT_END", name);
        }
    }

    let elapsed = start_time.elapsed();
    let millis = elapsed.as_millis();

    println!(
        "{}",
        format!("Execution complete in {}ms.", millis).green().bold()
    );

    println!(
        "\n{}",
        "INTENT LEDGER (Cryptographic Proof):".yellow().bold()
    );
    for entry in ledger.history {
        println!("{}", entry.cyan());
    }
    println!(
        "{}",
        format!("Final Chain Hash: 0x{}", ledger.previous_hash)
            .magenta()
            .bold()
    );

    Ok(())
}

fn init_axiom_project() -> io::Result<()> {
    let file_path = "main.ax";
    if Path::new(file_path).exists() {
        println!(
            "{}",
            format!("⚠️ '{file_path}' already exists.")
                .yellow()
                .bold()
        );
        return Ok(());
    }

    let boilerplate = format!(
        "// Axiom - AI-Native Language\n\n\
         intent \"Hello World\" {{\n\
             give(\"Hello, Axiom!\");\n\
         }}\n"
    );
    std::fs::write(file_path, boilerplate)?;

    println!(
        "{}",
        format!("🧠 Initializing new Axiom project in {file_path}")
            .green()
            .bold()
    );
    println!(
        "{}",
        "✨ Created main.ax with AI-Intent boilerplate.".cyan()
    );
    Ok(())
}

fn create_project(name: &str) -> io::Result<()> {
    let path = Path::new(name);
    if path.exists() {
        println!(
            "{}",
            format!("⚠️  Axiom project '{name}' already exists.")
                .red()
                .bold()
        );
        return Ok(());
    }

    std::fs::create_dir(path)?;
    let main_file = path.join("main.ax");
    let boilerplate = format!(
        "// Axiom - AI-Native Language\n// Project: {name}\n\n\
         intent \"Hello World\" {{\n\
             give(\"Hello, Axiom!\");\n\
         }}\n"
    );
    std::fs::write(main_file, boilerplate)?;

    println!(
        "{}",
        format!("🧠 Initializing new Axiom project: {name}")
            .green()
            .bold()
    );
    println!(
        "{}",
        "✨ Created main.ax with AI-Intent boilerplate.".cyan()
    );
    Ok(())
}

fn xerith() -> Result<(), Box<dyn Error>> {
    println!(
        "{}",
        "⚡ Xerith Compiler Frontend: Tokenizing..."
            .magenta()
            .bold()
    );
    let tokens = read_tokens("main.ax")?;
    println!("{}", "✅ Tokenization Complete. Output:".green());
    for (index, token) in tokens.iter().enumerate() {
        println!("  {}: {}", index + 1, token.display().cyan());
    }
    Ok(())
}

fn weave() -> Result<(), Box<dyn Error>> {
    println!(
        "{}",
        "⚙️  Weaving Axiom code into neural-optimized binary...".cyan()
    );
    let tokens = read_tokens("main.ax")?;
    let ast = parse_tokens(&tokens).map_err(|msg| {
        io::Error::new(io::ErrorKind::InvalidData, format!("Syntax Error: {msg}"))
    })?;
    for node in &ast {
        if let AstNode::Intent { body, .. } = node {
            for statement in body {
                if let AstNode::FunctionCall { name, args } = statement {
                    if name == "give" {
                        if let [AstNode::StringLiteral(text)] = args.as_slice() {
                            println!(
                                "{} {}",
                                "🐰 AXIOM OUTPUT:".magenta().bold(),
                                text.white().bold()
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn parse_file() -> Result<(), Box<dyn Error>> {
    println!("{}", "🌳 Xerith Parser: Building AST...".magenta().bold());
    let tokens = read_tokens("main.ax")?;
    let ast =
        parse_tokens(&tokens).map_err(|msg| io::Error::new(io::ErrorKind::InvalidData, msg))?;
    println!("{}", "✅ AST Successfully Built!".green().bold());
    println!("{ast:#?}");
    Ok(())
}

fn remember_memory(path: &Path, key: &str, value: &str) -> Result<String, String> {
    let mut memory = match std::fs::read_to_string(path) {
        Ok(content) => serde_json::from_str::<serde_json::Value>(&content).map_err(|error| {
            format!(
                "Failed to parse memory file '{}': {}",
                path.display(),
                error
            )
        })?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => serde_json::json!({}),
        Err(error) => {
            return Err(format!(
                "Failed to read memory file '{}': {}",
                path.display(),
                error
            ));
        }
    };

    let object = memory.as_object_mut().ok_or_else(|| {
        format!(
            "Memory file '{}' must contain a JSON object.",
            path.display()
        )
    })?;
    object.insert(key.to_owned(), serde_json::Value::String(value.to_owned()));
    let serialized = serde_json::to_string_pretty(&memory)
        .map_err(|error| format!("Failed to serialize memory: {}", error))?;
    std::fs::write(path, serialized).map_err(|error| {
        format!(
            "Failed to write memory file '{}': {}",
            path.display(),
            error
        )
    })?;

    Ok(format!("[Memory Saved: {} = {}]", key, value))
}

fn recall_memory(path: &Path, key: &str) -> Result<String, String> {
    let content = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok("[Memory Not Found]".to_owned());
        }
        Err(error) => {
            return Err(format!(
                "Failed to read memory file '{}': {}",
                path.display(),
                error
            ));
        }
    };
    let memory: serde_json::Value = serde_json::from_str(&content).map_err(|error| {
        format!(
            "Failed to parse memory file '{}': {}",
            path.display(),
            error
        )
    })?;
    Ok(memory
        .get(key)
        .map(|value| value.as_str().unwrap_or("").to_owned())
        .unwrap_or_else(|| "[Memory Not Found]".to_owned()))
}

fn execute_builtin(name: &str, args: &[String]) -> Result<String, String> {
    match name {
        "add" | "sub" | "mul" => {
            if args.len() != 2 {
                return Err(format!(
                    "Function '{}' requires exactly two arguments.",
                    name
                ));
            }

            let left: f64 = args[0]
                .parse()
                .map_err(|_| format!("'{}' is not a valid number.", args[0]))?;
            let right: f64 = args[1]
                .parse()
                .map_err(|_| format!("'{}' is not a valid number.", args[1]))?;

            let result = match name {
                "add" => left + right,
                "sub" => left - right,
                _ => left * right,
            };
            Ok(result.to_string())
        }
        "upper" => match args {
            [value] => Ok(value.to_uppercase()),
            _ => Err("Function 'upper' requires exactly one argument.".to_owned()),
        },
        "concat" => Ok(args.concat()),
        "write_file" => {
            let [path, content] = args else {
                return Err("Function 'write_file' requires a path and content.".to_owned());
            };
            std::fs::write(path, content)
                .map(|()| format!("[Success: Data written to {}]", path))
                .map_err(|error| format!("Error writing file '{}': {}", path, error))
        }
        "read_file" => {
            let [path] = args else {
                return Err("Function 'read_file' requires exactly one path.".to_owned());
            };
            std::fs::read_to_string(path)
                .map_err(|error| format!("Error reading file '{}': {}", path, error))
        }
        "json_get" => {
            let json_str = args.first().map(String::as_str).unwrap_or("{}");
            let key = args.get(1).map(String::as_str).unwrap_or("");

            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(json_str) {
                if let Some(value) = parsed.get(key) {
                    if let Some(string_value) = value.as_str() {
                        return Ok(string_value.to_owned());
                    }
                    return Ok(value.to_string());
                }
            }
            Ok(format!("[Error: Key '{}' not found in JSON]", key))
        }
        "split" => {
            let text = args.first().map(String::as_str).unwrap_or("");
            let delimiter = args.get(1).map(String::as_str).unwrap_or(",");
            Ok(text.split(delimiter).collect::<Vec<_>>().join("\u{1F}"))
        }
        "lower" => match args {
            [value] => Ok(value.to_lowercase()),
            _ => Err("Function 'lower' requires exactly one argument.".to_owned()),
        },
        "replace" => match args {
            [text, from, to] => Ok(text.replace(from, to)),
            _ => Err("Function 'replace' requires exactly three arguments.".to_owned()),
        },
        "length" => {
            let text = args.first().map(String::as_str).unwrap_or("");
            Ok(text.chars().count().to_string())
        },
        "contains" => {
            let text = args.first().map(String::as_str).unwrap_or("");
            let search = args.get(1).map(String::as_str).unwrap_or("");
            Ok(text.contains(search).to_string())
        }
        "substring" => {
            let text = args.first().map(String::as_str).unwrap_or("");
            let start = args
                .get(1)
                .map(String::as_str)
                .unwrap_or("0")
                .parse::<usize>()
                .unwrap_or(0);
            let length = args
                .get(2)
                .map(String::as_str)
                .unwrap_or("999")
                .parse::<usize>()
                .unwrap_or(999);

            Ok(text.chars().skip(start).take(length).collect())
        }
        "min" | "max" => {
            let a = args
                .first()
                .map(String::as_str)
                .unwrap_or("0")
                .parse::<f64>()
                .unwrap_or(0.0);
            let b = args
                .get(1)
                .map(String::as_str)
                .unwrap_or("0")
                .parse::<f64>()
                .unwrap_or(0.0);
            Ok(if name == "min" {
                if a < b { a } else { b }.to_string()
            } else {
                if a > b { a } else { b }.to_string()
            })
        }
        "round" => {
            let number = args
                .first()
                .map(String::as_str)
                .unwrap_or("0")
                .parse::<f64>()
                .unwrap_or(0.0);
            Ok(number.round().to_string())
        }
        "seal" => {
            use base64::Engine;

            let text = args.first().map(String::as_str).unwrap_or("");
            Ok(base64::engine::general_purpose::STANDARD.encode(text.as_bytes()))
        }
        "unseal" => {
            use base64::Engine;

            let text = args.first().map(String::as_str).unwrap_or("");
            Ok(
                match base64::engine::general_purpose::STANDARD.decode(text.as_bytes()) {
                    Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
                    Err(error) => format!("[Base64 Decode Error: {}]", error),
                },
            )
        }
        "scan" => {
            let pattern = args.first().map(String::as_str).unwrap_or("");
            let text = args.get(1).map(String::as_str).unwrap_or("");

            Ok(match regex::Regex::new(pattern) {
                Ok(regex) => regex.is_match(text).to_string(),
                Err(error) => format!("[Regex Error: {}]", error),
            })
        }
        "arrange" => {
            let list_str = args.first().map(String::as_str).unwrap_or("");
            let mut items: Vec<&str> = list_str.split('\u{1F}').collect();
            items.sort();
            Ok(items.join("\u{1F}"))
        }
        "input" => {
            let prompt = args.first().map(String::as_str).unwrap_or("");
            println!("{} {}", "⌨️  PROMPT:".yellow().bold(), prompt);
            let mut user_input = String::new();
            std::io::stdin()
                .read_line(&mut user_input)
                .map_err(|error| format!("Failed to read user input: {}", error))?;
            Ok(user_input.trim().to_owned())
        }
        "random" => {
            use rand::Rng;

            let min = match args.first() {
                Some(value) => value
                    .parse::<i32>()
                    .map_err(|_| format!("'{}' is not a valid minimum integer.", value))?,
                None => 0,
            };
            let max = match args.get(1) {
                Some(value) => value
                    .parse::<i32>()
                    .map_err(|_| format!("'{}' is not a valid maximum integer.", value))?,
                None => 100,
            };
            if min > max {
                return Err(format!(
                    "Random range minimum ({}) must not exceed maximum ({}).",
                    min, max
                ));
            }
            Ok(rand::thread_rng().gen_range(min..=max).to_string())
        }
        "sha256" => {
            let text = args.first().map(String::as_str).unwrap_or("");
            let mut hasher = Sha256::new();
            hasher.update(text.as_bytes());
            Ok(hex::encode(hasher.finalize()))
        }
        "timestamp" => {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            Ok(now.to_string())
        }
        "date" => {
            let now = chrono::Local::now();
            Ok(now.format("%Y-%m-%d %H:%M:%S").to_string())
        }
        "run_shell" => {
            let command = args.first().map(String::as_str).unwrap_or("");

            #[cfg(target_os = "windows")]
            let output = {
                use std::os::windows::process::CommandExt;

                let command_line = format!("\"{}\"", command);
                std::process::Command::new("cmd")
                    .raw_arg(format!("/S /C {}", command_line))
                    .output()
            };

            #[cfg(not(target_os = "windows"))]
            let output = std::process::Command::new("sh")
                .args(["-c", command])
                .output();

            Ok(match output {
                Ok(output) => {
                    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();

                    if !stdout.is_empty() {
                        stdout
                    } else if !stderr.is_empty() {
                        format!("[Error: {}]", stderr)
                    } else {
                        "[Command executed with no output]".to_owned()
                    }
                }
                Err(error) => format!("[Failed to execute: {}]", error),
            })
        }
        "env" => {
            let variable_name = args.first().map(String::as_str).unwrap_or("");
            Ok(std::env::var(variable_name)
                .unwrap_or_else(|_| format!("[Env '{}' not set]", variable_name)))
        }
        "trim" => match args {
            [value] => Ok(value.trim().to_owned()),
            _ => Err("Function 'trim' requires exactly one argument.".to_owned()),
        },
        "tally" => Ok(args
            .first()
            .map(String::as_str)
            .unwrap_or("")
            .split('\u{1F}')
            .count()
            .to_string()),
        "gather" => {
            let list_str = args.first().map(String::as_str).unwrap_or("");
            let new_item = args.get(1).map(String::as_str).unwrap_or("");
            Ok(if list_str.is_empty() {
                new_item.to_owned()
            } else {
                format!("{}\u{1F}{}", list_str, new_item)
            })
        }
        "pick" => {
            let list_str = args.first().map(String::as_str).unwrap_or("");
            let index_str = args.get(1).map(String::as_str).unwrap_or("0");
            let index: usize = index_str.parse().unwrap_or(0);

            let items: Vec<&str> = list_str.split('\u{1F}').collect();
            Ok(if index < items.len() {
                items[index].to_string()
            } else {
                "[Error: Index out of bounds]".to_string()
            })
        }
        "stash" => {
            let map_str = args.first().map(String::as_str).unwrap_or("{}");
            let key = args.get(1).map(String::as_str).unwrap_or("");
            let val = args.get(2).map(String::as_str).unwrap_or("");

            let mut map = if map_str.is_empty() || map_str == "{}" {
                json!({})
            } else {
                serde_json::from_str::<serde_json::Value>(map_str).unwrap_or(json!({}))
            };

            if let serde_json::Value::Object(ref mut obj) = map {
                obj.insert(key.to_owned(), json!(val));
            }
            Ok(map.to_string())
        }
        "reveal" => {
            let map_str = args.first().map(String::as_str).unwrap_or("{}");
            let key = args.get(1).map(String::as_str).unwrap_or("");

            if let Ok(map) = serde_json::from_str::<serde_json::Value>(map_str) {
                if let Some(val) = map.get(key) {
                    return Ok(val.as_str().unwrap_or(&val.to_string()).to_string());
                }
            }
            Ok("[Error: Key not found]".to_string())
        }
        "to_json" => {
            let [key, value] = args else {
                return Err("Function 'to_json' requires a key and value.".to_owned());
            };
            let mut object = serde_json::Map::new();
            object.insert(key.clone(), serde_json::Value::String(value.clone()));
            Ok(serde_json::Value::Object(object).to_string())
        }
        "make_dir" => {
            let [path] = args else {
                return Err("Function 'make_dir' requires exactly one path.".to_owned());
            };
            std::fs::create_dir_all(path)
                .map(|()| format!("[Dir created: {}]", path))
                .map_err(|error| format!("Failed to create directory '{}': {}", path, error))
        }
        "list_dir" => {
            let path = args.first().map(String::as_str).unwrap_or(".");
            let entries = std::fs::read_dir(path)
                .map_err(|error| format!("Failed to list directory '{}': {}", path, error))?;
            let mut files = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|error| {
                    format!("Failed to read an entry in directory '{}': {}", path, error)
                })?;
                let name = entry.file_name().into_string().map_err(|name| {
                    format!(
                        "Directory entry in '{}' is not valid UTF-8: {:?}",
                        path, name
                    )
                })?;
                files.push(name);
            }
            Ok(files.join("\u{1F}"))
        }
        "keys" => {
            let map_str = args.first().map(String::as_str).unwrap_or("{}");
            match serde_json::from_str::<serde_json::Value>(map_str) {
                Ok(serde_json::Value::Object(map)) => {
                    Ok(map.keys().cloned().collect::<Vec<_>>().join("\u{1F}"))
                }
                Ok(_) => Err("Function 'keys' requires a JSON object.".to_owned()),
                Err(error) => Err(format!("Invalid JSON for 'keys': {}", error)),
            }
        }
        "values" => {
            let map_str = args.first().map(String::as_str).unwrap_or("{}");
            match serde_json::from_str::<serde_json::Value>(map_str) {
                Ok(serde_json::Value::Object(map)) => {
                    let mut values = Vec::new();
                    for value in map.values() {
                        values.push(value.as_str().unwrap_or(&value.to_string()).to_owned());
                    }
                    Ok(values.join("\u{1F}"))
                }
                Ok(_) => Err("Function 'values' requires a JSON object.".to_owned()),
                Err(error) => Err(format!("Invalid JSON for 'values': {}", error)),
            }
        }
        "json_set" => {
            let json_str = args.first().map(String::as_str).unwrap_or("{}");
            let key = args.get(1).map(String::as_str).unwrap_or("");
            let value = args.get(2).map(String::as_str).unwrap_or("");

            let mut parsed = serde_json::from_str::<serde_json::Value>(json_str)
                .unwrap_or_else(|_| serde_json::json!({}));
            match &mut parsed {
                serde_json::Value::Object(object) => {
                    object.insert(key.to_owned(), serde_json::Value::String(value.to_owned()));
                    Ok(parsed.to_string())
                }
                _ => Err("Function 'json_set' requires a JSON object as the first argument."
                    .to_owned()),
            }
        }
        "extract_json" => {
            let text = args.first().map(String::as_str).unwrap_or("");
            if let Some(start) = text.find('{') {
                if let Some(end) = text.rfind('}') {
                    if end >= start {
                        return Ok(text[start..=end].to_string());
                    }
                }
            }
            Ok(text.to_owned())
        }
        "file_exists" => {
            let [path] = args else {
                return Err("Function 'file_exists' requires exactly one path.".to_owned());
            };
            Ok(std::path::Path::new(path).exists().to_string())
        }
        "file_append" => {
            let [path, content] = args else {
                return Err("Function 'file_append' requires a path and content.".to_owned());
            };
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .map_err(|error| format!("Failed to append to '{}': {}", path, error))?;
            use std::io::Write;
            file.write_all(content.as_bytes())
                .map(|()| format!("[Appended to {}]", path))
                .map_err(|error| format!("Failed to write data to '{}': {}", path, error))
        }
        "uuid" => Ok(uuid::Uuid::new_v4().to_string()),
        "cpu_usage" => {
            let mut system = sysinfo::System::new_all();
            system.refresh_all();
            let usage = system.global_cpu_usage();
            Ok(format!("{:.2}", usage))
        }
        "remember" => {
            let [key, value] = args else {
                return Err("Function 'remember' requires a key and value.".to_owned());
            };
            remember_memory(Path::new(".axiom_memory.json"), key, value)
        }
        "recall" => {
            let [key] = args else {
                return Err("Function 'recall' requires exactly one key.".to_owned());
            };
            recall_memory(Path::new(".axiom_memory.json"), key)
        }
        "embed" => {
            use rand::Rng;

            let mut rng = rand::thread_rng();
            let vector: Vec<f64> = (0..10).map(|_| rng.gen_range(-1.0..1.0)).collect();
            serde_json::to_string(&vector)
                .map_err(|error| format!("Failed to serialize embedding: {}", error))
        }
        "cosine_similarity" => {
            let [first, second] = args else {
                return Err(
                    "Function 'cosine_similarity' requires exactly two JSON vectors.".to_owned(),
                );
            };
            let first: Vec<f64> = serde_json::from_str(first)
                .map_err(|error| format!("Invalid first JSON vector: {}", error))?;
            let second: Vec<f64> = serde_json::from_str(second)
                .map_err(|error| format!("Invalid second JSON vector: {}", error))?;

            if first.len() != second.len() || first.is_empty() {
                return Err("Error: Vector dimensions mismatch".to_owned());
            }

            let (mut dot_product, mut first_magnitude, mut second_magnitude) = (0.0, 0.0, 0.0);
            for (first_value, second_value) in first.iter().zip(&second) {
                dot_product += first_value * second_value;
                first_magnitude += first_value * first_value;
                second_magnitude += second_value * second_value;
            }

            if first_magnitude == 0.0 || second_magnitude == 0.0 {
                return Ok("0.0000".to_owned());
            }

            let similarity = dot_product / (first_magnitude.sqrt() * second_magnitude.sqrt());
            Ok(format!("{:.4}", similarity))
        }
        "wait" => Ok(format!(
            "[Waited for {}ms]",
            args.first().map(String::as_str).unwrap_or("0")
        )),
        _ => Err(format!("Unknown function '{}'.", name)),
    }
}

fn evaluate_node(
    node: &AstNode,
    variables: &mut HashMap<String, String>,
    actions: &HashMap<String, (Vec<String>, Vec<AstNode>)>,
) -> Result<String, String> {
    match node {
        AstNode::StringLiteral(value) => {
            let mut interpolated = value.clone();
            for (name, variable_value) in variables.iter() {
                interpolated = interpolated.replace(&format!("{{{}}}", name), variable_value);
            }
            Ok(interpolated)
        }
        AstNode::NumberLiteral(value) => Ok(value.clone()),
        AstNode::BinaryOp { left, op, right } => {
            let left_value = evaluate_node(left, variables, actions)?;
            let right_value = evaluate_node(right, variables, actions)?;

            if let (Ok(left_number), Ok(right_number)) =
                (left_value.parse::<f64>(), right_value.parse::<f64>())
            {
                let result = match op.as_str() {
                    "+" => (left_number + right_number).to_string(),
                    "-" => (left_number - right_number).to_string(),
                    "*" => (left_number * right_number).to_string(),
                    "/" if right_number != 0.0 => (left_number / right_number).to_string(),
                    "/" => return Err("Error: Division by zero.".to_owned()),
                    "%" if right_number != 0.0 => (left_number % right_number).to_string(),
                    "%" => return Err("Error: Modulo by zero.".to_owned()),
                    ">" => (left_number > right_number).to_string(),
                    "<" => (left_number < right_number).to_string(),
                    ">=" => (left_number >= right_number).to_string(),
                    "<=" => (left_number <= right_number).to_string(),
                    "==" => (left_number == right_number).to_string(),
                    "!=" => (left_number != right_number).to_string(),
                    _ => return Err(format!("Unsupported binary operator '{}'.", op)),
                };
                return Ok(result);
            }

            match op.as_str() {
                "+" => Ok(format!("{}{}", left_value, right_value)),
                "==" => Ok((left_value == right_value).to_string()),
                "!=" => Ok((left_value != right_value).to_string()),
                _ => Err(format!("Operator '{}' is not valid for these values.", op)),
            }
        }
        AstNode::VarUsage(name) => variables
            .get(name)
            .cloned()
            .ok_or_else(|| format!("Variable '{}' is not defined.", name)),
        AstNode::ListLiteral(items) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                values.push(evaluate_node(item, variables, actions)?);
            }
            Ok(values.join("\u{1F}"))
        }
        AstNode::FunctionCall { name, args } => {
            if actions.contains_key(name) {
                return Err(format!(
                    "Action '{}' has no return value and cannot be used in an expression.",
                    name
                ));
            }
            let evaluated_args = args
                .iter()
                .map(|arg| evaluate_node(arg, variables, actions))
                .collect::<Result<Vec<_>, _>>()?;
            execute_builtin(name, &evaluated_args)
        }
        _ => Err("This AST node cannot be used as an expression.".to_owned()),
    }
}

async fn execute_block(
    body: &[AstNode],
    variables: &mut HashMap<String, String>,
    actions: &mut HashMap<String, (Vec<String>, Vec<AstNode>)>,
    ledger: &mut IntentLedger,
    executed: &mut bool,
) -> Result<Option<String>, Box<dyn Error>> {
    let mut current_persona = variables.get("__persona__").cloned();

    for statement in body {
        match statement {
            AstNode::Return(expression) => match evaluate_node(expression, variables, actions) {
                Ok(value) => {
                    println!("↩️ RETURNING: {}", value);
                    return Ok(Some(value));
                }
                Err(error) => {
                    println!("{}", format!("❌ Evaluation Error: {}", error).red());
                    ledger.log_action("EVALUATION_ERROR", &error);
                }
            },
            AstNode::Bring(file_path) => {
                println!("📦 BRINGING MODULE: {}", file_path);

                let content = match std::fs::read_to_string(file_path) {
                    Ok(content) => content,
                    Err(error) => {
                        println!("❌ Module not found: {} ({})", file_path, error);
                        return Err(error.into());
                    }
                };

                let tokens = tokenize(&content).map_err(|message| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Syntax error in {}: {}", file_path, message),
                    )
                })?;
                let module_ast = parse_tokens(&tokens).map_err(|message| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Parse error in {}: {}", file_path, message),
                    )
                })?;

                for node in &module_ast {
                    if let AstNode::Intent {
                        name,
                        body: module_body,
                        ..
                    } = node
                    {
                        println!("   ↳ Executing brought Intent: {}", name);
                        let _ = Box::pin(execute_block(
                            module_body,
                            variables,
                            actions,
                            ledger,
                            executed,
                        ))
                        .await?;
                    }
                }
            }
            AstNode::Attempt {
                try_body,
                catch_body,
                error_var,
            } => match Box::pin(execute_block(
                try_body, variables, actions, ledger, executed,
            ))
            .await
            {
                Ok(Some(value)) => return Ok(Some(value)),
                Ok(None) => {}
                Err(error) => {
                    let error_message = error.to_string();
                    println!(
                        "{}",
                        format!("⚠️ CAUGHT EXCEPTION: {}", error_message)
                            .yellow()
                            .bold()
                    );
                    ledger.log_action("EXCEPTION_CAUGHT", &error_message);
                    variables.insert(error_var.clone(), error_message);
                    if let Some(value) = Box::pin(execute_block(
                        catch_body, variables, actions, ledger, executed,
                    ))
                    .await?
                    {
                        return Ok(Some(value));
                    }
                }
            },
            AstNode::Action {
                name,
                params,
                body: action_body,
            } => {
                match actions.get(name) {
                    Some((existing_params, existing_body))
                        if existing_params == params && existing_body == action_body =>
                    {
                        continue;
                    }
                    Some(_) => {
                        let error = format!("Action '{}' is already defined differently.", name);
                        println!("{}", format!("❌ Action Error: {}", error).red());
                        ledger.log_action("ACTION_ERROR", &error);
                        continue;
                    }
                    None => {}
                }
                actions.insert(name.clone(), (params.clone(), action_body.clone()));
                println!("{} {}", "⚙️ ACTION DEFINED:".yellow().bold(), name.cyan());
                ledger.log_action("ACTION_DEFINED", name);
                *executed = true;
            }
            AstNode::VarDecl {
                name: variable_name,
                value,
            } => {
                let result = if let AstNode::FunctionCall {
                    name: function_name,
                    args,
                } = value.as_ref()
                {
                    if function_name == "infer" || function_name == "why" {
                        let prompt = args
                            .iter()
                            .map(|arg| evaluate_node(arg, variables, actions))
                            .collect::<Result<Vec<_>, _>>()
                            .map(|args| args.join(" "));

                        match prompt {
                            Ok(prompt) => {
                                println!(
                                    "{}",
                                    if function_name == "why" {
                                        "🧠 Requesting Explainable AI..."
                                    } else {
                                        "🧠 Contacting Groq AI..."
                                    }
                                    .cyan()
                                );
                                match call_groq(
                                    &prompt,
                                    function_name == "why",
                                    current_persona.clone(),
                                    None,
                                )
                                .await
                                {
                                    Ok(response) => {
                                        println!(
                                            "{}",
                                            format!("🤖 AI RESPONSE:\n{}", response).green().bold()
                                        );
                                        let action = if function_name == "why" {
                                            "AI_DECISION"
                                        } else {
                                            "AI_INFERENCE"
                                        };
                                        ledger.log_action(action, &response);
                                        Ok(response)
                                    }
                                    Err(error) => {
                                        let error = error.to_string();
                                        println!("{}", format!("❌ AI Error: {}", error).red());
                                        ledger.log_action("AI_ERROR", &error);
                                        return Err(error.into());
                                    }
                                }
                            }
                            Err(error) => Err(error),
                        }
                    } else {
                        evaluate_node(value, variables, actions)
                    }
                } else {
                    evaluate_node(value, variables, actions)
                };

                match result {
                    Ok(result) => {
                        variables.insert(variable_name.clone(), result.clone());
                        println!(
                            "{} {}",
                            "📦 VAR STORED:".blue().bold(),
                            format!("{} = {}", variable_name, result).cyan()
                        );
                        ledger.log_action("VAR_ASSIGN", &format!("{} = {}", variable_name, result));
                        *executed = true;
                    }
                    Err(error) => {
                        println!("{}", format!("❌ Evaluation Error: {}", error).red());
                        ledger.log_action("EVALUATION_ERROR", &error);
                    }
                }
            }
            AstNode::Assign { name, value } => match evaluate_node(value, variables, actions) {
                Ok(result) => {
                    variables.insert(name.clone(), result.clone());
                    println!(
                        "{} {}",
                        "📝 VAR UPDATED:".yellow().bold(),
                        format!("{} = {}", name, result).cyan()
                    );
                    ledger.log_action("VAR_UPDATE", &format!("{} = {}", name, result));
                    *executed = true;
                }
                Err(error) => {
                    println!("{}", format!("❌ Evaluation Error: {}", error).red());
                    ledger.log_action("EVALUATION_ERROR", &error);
                }
            },
            AstNode::While {
                condition,
                body: loop_body,
            } => {
                println!("{}", "♾️  STARTING WHILE LOOP".magenta());
                let mut loop_count = 0;
                loop {
                    let condition_value = evaluate_node(condition, variables, actions)
                        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                    if condition_value != "true" {
                        break;
                    }
                    loop_count += 1;
                    if loop_count > 10_000 {
                        return Err(
                            io::Error::other("Infinite loop detected! (Limit: 10000)").into()
                        );
                    }
                    if let Some(value) = Box::pin(execute_block(
                        loop_body, variables, actions, ledger, executed,
                    ))
                    .await?
                    {
                        return Ok(Some(value));
                    }
                }
                println!("{}", "♾️  LOOP FINISHED".magenta());
            }
            AstNode::Retry {
                count,
                body: retry_body,
            } => {
                let count_value = variables.get(count).unwrap_or(count);
                let max_retries = count_value.parse::<usize>().map_err(|error| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("Retry count '{}' is invalid: {}", count_value, error),
                    )
                })?;
                println!("🔄 STARTING RETRY BLOCK (Max Attempts: {})", max_retries);

                for attempt in 1..=max_retries {
                    println!("   ➡️ Attempt {}/{}", attempt, max_retries);
                    match Box::pin(execute_block(
                        retry_body, variables, actions, ledger, executed,
                    ))
                    .await
                    {
                        Ok(Some(value)) => return Ok(Some(value)),
                        Ok(None) => {
                            println!("✅ Attempt {} Successful.", attempt);
                            break;
                        }
                        Err(error) => {
                            println!("❌ Attempt {} Failed: {}", attempt, error);
                            ledger.log_action("RETRY_FAILED", &error.to_string());
                            if attempt == max_retries {
                                println!("🛑 All retries exhausted. Aborting.");
                                return Err(error);
                            }
                            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                        }
                    }
                }
            }
            AstNode::Parallel(parallel_body) => {
                println!("⚡ STARTING PARALLEL EXECUTION (Concurrent Agents)");
                let tasks = parallel_body.iter().cloned().map(|statement| {
                    let mut local_variables = variables.clone();
                    let mut local_actions = actions.clone();
                    let mut local_ledger = IntentLedger::new();
                    let mut local_executed = false;
                    async move {
                        execute_block(
                            std::slice::from_ref(&statement),
                            &mut local_variables,
                            &mut local_actions,
                            &mut local_ledger,
                            &mut local_executed,
                        )
                        .await
                    }
                });
                let results = futures::future::join_all(tasks).await;
                let mut failed = false;
                for result in results {
                    if let Err(error) = result {
                        println!("❌ Parallel Task Failed: {}", error);
                        ledger.log_action("PARALLEL_TASK_FAILED", &error.to_string());
                        failed = true;
                    }
                }
                println!("⚡ PARALLEL EXECUTION FINISHED");
                *executed = true;
                if failed {
                    return Err(io::Error::other("One or more parallel tasks failed").into());
                }
            }
            AstNode::When {
                condition,
                body: when_body,
                otherwise,
            } => match evaluate_node(condition, variables, actions) {
                Ok(value) if value == "true" => {
                    println!("{}", "✨ WHEN true".yellow());
                    if let Some(value) = Box::pin(execute_block(
                        when_body, variables, actions, ledger, executed,
                    ))
                    .await?
                    {
                        return Ok(Some(value));
                    }
                }
                Ok(_) => {
                    if let Some(otherwise_body) = otherwise {
                        println!("{}", "✨ OTHERWISE true".yellow());
                        if let Some(value) = Box::pin(execute_block(
                            otherwise_body,
                            variables,
                            actions,
                            ledger,
                            executed,
                        ))
                        .await?
                        {
                            return Ok(Some(value));
                        }
                    }
                }
                Err(error) => {
                    println!("{}", format!("❌ Condition Error: {}", error).red());
                    ledger.log_action("CONDITION_ERROR", &error);
                }
            },
            AstNode::Repeat {
                count,
                body: repeat_body,
            } => {
                let count_value = variables.get(count).unwrap_or(count);
                let iterations = match count_value.parse::<usize>() {
                    Ok(iterations) => iterations,
                    Err(_) => {
                        let error = format!(
                            "Repeat count '{}' is not a valid non-negative integer.",
                            count_value
                        );
                        println!("{}", format!("❌ {}", error).red());
                        ledger.log_action("EXECUTION_ERROR", &error);
                        continue;
                    }
                };

                println!(
                    "{}",
                    format!("🔄 REPEATING {} times...", iterations).magenta()
                );
                for iteration in 0..iterations {
                    println!("   ➡️ Iteration {}/{}", iteration + 1, iterations);
                    if let Some(value) = Box::pin(execute_block(
                        repeat_body,
                        variables,
                        actions,
                        ledger,
                        executed,
                    ))
                    .await?
                    {
                        return Ok(Some(value));
                    }
                }
            }

            AstNode::RepeatOver {
                item_name,
                list,
                body: loop_body,
            } => {
                let list_value = match evaluate_node(list, variables, actions) {
                    Ok(value) => value,
                    Err(error) => {
                        println!("{}", format!("❌ List Evaluation Error: {}", error).red());
                        ledger.log_action("EVALUATION_ERROR", &error);
                        continue;
                    }
                };
                let items: Vec<&str> = if list_value.is_empty() {
                    Vec::new()
                } else {
                    list_value.split('\u{1F}').collect()
                };

                println!(
                    "{}",
                    format!("🔄 LOOPING OVER LIST ({} items)...", items.len()).magenta()
                );
                for (index, item) in items.iter().enumerate() {
                    variables.insert(item_name.clone(), item.to_string());
                    println!("   ➡️ Item {}/{}: {}", index + 1, items.len(), item);
                    if let Some(value) = Box::pin(execute_block(
                        loop_body, variables, actions, ledger, executed,
                    ))
                    .await?
                    {
                        return Ok(Some(value));
                    }
                }
            }
            AstNode::FunctionCall {
                name: function_name,
                args,
            } => {
                let evaluated_args = match args
                    .iter()
                    .map(|arg| evaluate_node(arg, variables, actions))
                    .collect::<Result<Vec<_>, _>>()
                {
                    Ok(args) => args,
                    Err(error) => {
                        println!("{}", format!("❌ Evaluation Error: {}", error).red());
                        ledger.log_action("EVALUATION_ERROR", &error);
                        continue;
                    }
                };

                if function_name == "http_get" {
                    let Some(url) = evaluated_args.first() else {
                        let error = "Function 'http_get' requires a URL.".to_owned();
                        println!("{}", format!("❌ HTTP Error: {}", error).red());
                        ledger.log_action("HTTP_ERROR", &error);
                        continue;
                    };
                    println!("{} Fetching URL: {}", "🌐".blue().bold(), url);

                    let client = reqwest::Client::new();
                    let response = client
                        .get(url)
                        .header("User-Agent", "Axiom-Agent/1.0")
                        .send()
                        .await;

                    match response {
                        Ok(response) => match response.text().await {
                            Ok(text) => {
                                let truncated = if text.len() > 300 {
                                    let mut end = 300;
                                    while !text.is_char_boundary(end) {
                                        end -= 1;
                                    }
                                    format!("{}... [TRUNCATED]", &text[..end])
                                } else {
                                    text.clone()
                                };
                                println!(
                                    "{}",
                                    format!(
                                        "🌐 HTTP RESPONSE (Length: {}):\n{}",
                                        text.len(),
                                        truncated
                                    )
                                    .green()
                                );
                                ledger.log_action("HTTP_GET_SUCCESS", url);
                                *executed = true;
                            }
                            Err(error) => {
                                println!(
                                    "{}",
                                    format!("❌ Failed to read response: {}", error).red()
                                );
                                ledger.log_action("HTTP_ERROR", &error.to_string());
                                return Err(error.into());
                            }
                        },
                        Err(error) => {
                            println!("{}", format!("❌ Request failed: {}", error).red());
                            ledger.log_action("HTTP_ERROR", &error.to_string());
                            return Err(error.into());
                        }
                    }
                } else if function_name == "http_post" {
                    let (Some(url), Some(payload)) =
                        (evaluated_args.first(), evaluated_args.get(1))
                    else {
                        let error =
                            "Function 'http_post' requires a URL and JSON payload.".to_owned();
                        println!("{}", format!("❌ HTTP POST Error: {}", error).red());
                        ledger.log_action("HTTP_POST_ERROR", &error);
                        return Err(io::Error::new(io::ErrorKind::InvalidInput, error).into());
                    };
                    println!("{} Sending POST to: {}", "🌐".blue().bold(), url);

                    let response = reqwest::Client::new()
                        .post(url)
                        .header("User-Agent", "Axiom-Agent/1.0")
                        .header("Content-Type", "application/json")
                        .body(payload.clone())
                        .send()
                        .await;

                    match response {
                        Ok(response) => {
                            let status = response.status();
                            if !status.is_success() {
                                let error =
                                    format!("HTTP POST returned status {} for '{}'.", status, url);
                                println!("{}", format!("❌ HTTP POST Failed: {}", error).red());
                                ledger.log_action("HTTP_POST_ERROR", &error);
                                return Err(io::Error::other(error).into());
                            }
                            println!("{}", format!("🌐 HTTP POST RESPONSE: {}", status).green());
                            ledger.log_action("HTTP_POST_SUCCESS", url);
                            *executed = true;
                        }
                        Err(error) => {
                            println!("{}", format!("❌ HTTP POST Failed: {}", error).red());
                            ledger.log_action("HTTP_POST_ERROR", &error.to_string());
                            return Err(error.into());
                        }
                    }
                } else if function_name == "sleep" {
                    let ms = match evaluated_args
                        .first()
                        .map(String::as_str)
                        .unwrap_or("0")
                        .parse::<u64>()
                    {
                        Ok(ms) => ms,
                        Err(error) => {
                            let message = format!("Invalid sleep duration: {}", error);
                            println!("{}", format!("❌ Sleep Error: {}", message).red());
                            ledger.log_action("SLEEP_ERROR", &message);
                            continue;
                        }
                    };
                    println!("⏳ Sleeping for {}ms...", ms);
                    tokio::time::sleep(tokio::time::Duration::from_millis(ms)).await;
                    ledger.log_action("SLEEP", &format!("{}ms", ms));
                    *executed = true;
                } else if function_name == "classify" {
                    let Some(text) = evaluated_args.first() else {
                        let error = "Function 'classify' requires text to classify.".to_owned();
                        println!("{}", format!("❌ Classification Error: {}", error).red());
                        ledger.log_action("AI_CLASSIFICATION_ERROR", &error);
                        continue;
                    };
                    println!("{} Classifying text: \"{}\"", "🧠".cyan().bold(), text);

                    let prompt = format!(
                        "Classify the following text as exactly one of these options: Positive, Negative, Neutral. Output only the word, no punctuation, no explanation.\n\nText: {}",
                        text
                    );

                    match call_groq(&prompt, false, current_persona.clone(), None).await {
                        Ok(response) => {
                            let clean_response = response.trim().replace('"', "");
                            println!(
                                "{}",
                                format!("🏷️  CLASSIFICATION: {}", clean_response)
                                    .green()
                                    .bold()
                            );
                            ledger.log_action("AI_CLASSIFICATION", &clean_response);
                            *executed = true;
                        }
                        Err(error) => {
                            println!("{}", format!("❌ Classification Error: {}", error).red());
                            ledger.log_action("AI_CLASSIFICATION_ERROR", &error.to_string());
                        }
                    }
                } else if function_name == "set_persona" {
                    let [persona] = evaluated_args.as_slice() else {
                        let error = "Function 'set_persona' requires exactly one persona string."
                            .to_owned();
                        println!("{}", format!("❌ Persona Error: {}", error).red());
                        ledger.log_action("PERSONA_ERROR", &error);
                        return Err(io::Error::new(io::ErrorKind::InvalidInput, error).into());
                    };
                    variables.insert("__persona__".to_owned(), persona.clone());
                    current_persona = Some(persona.clone());
                    println!(
                        "{}",
                        format!("🎭 AI PERSONA SET: {}", persona).yellow().bold()
                    );
                    ledger.log_action("PERSONA_CHANGED", persona);
                    *executed = true;
                } else if function_name == "assert" {
                    let condition = evaluated_args
                        .first()
                        .map(String::as_str)
                        .unwrap_or("false");
                    let message = evaluated_args
                        .get(1)
                        .map(String::as_str)
                        .unwrap_or("Assertion failed");
                    if condition != "true" {
                        println!(
                            "{}",
                            format!("❌ ASSERTION FAILED: {}", message).red().bold()
                        );
                        ledger.log_action("ASSERTION_FAILED", message);
                        return Err(io::Error::other(message.to_owned()).into());
                    }
                    println!("{}", format!("✅ ASSERTION PASSED: {}", message).green());
                    ledger.log_action("ASSERTION_PASSED", message);
                    *executed = true;
                } else if function_name == "exit" {
                    let code = evaluated_args
                        .first()
                        .map(String::as_str)
                        .unwrap_or("0")
                        .parse::<i32>()
                        .unwrap_or(0);
                    println!(
                        "{}",
                        format!("🛑 EXITING AXIOM VM WITH CODE: {}", code)
                            .red()
                            .bold()
                    );
                    std::process::exit(code);
                } else if function_name == "give" {
                    let message = evaluated_args.join(" ");
                    println!(
                        "{} {}",
                        "🟢 AVM EXECUTION:".green().bold(),
                        message.white().bold()
                    );
                    ledger.log_action("GIVE_OUTPUT", &message);
                    *executed = true;
                } else if function_name == "chat" {
                    let prompt = evaluated_args.first().cloned().unwrap_or_default();
                    let history = variables.get("__chat_history__").map(|history| {
                        serde_json::from_str::<Vec<serde_json::Value>>(history).unwrap_or_default()
                    });

                    println!("💬 Chatting with AI...");
                    match call_groq(&prompt, false, current_persona.clone(), history).await {
                        Ok(response) => {
                            println!("{}", format!("🤖 AI: {}", response).green().bold());

                            let mut history = variables
                                .get("__chat_history__")
                                .and_then(|history| {
                                    serde_json::from_str::<Vec<serde_json::Value>>(history).ok()
                                })
                                .unwrap_or_default();
                            history.push(json!({"role": "user", "content": prompt}));
                            history.push(json!({
                                "role": "assistant",
                                "content": response.clone()
                            }));
                            variables.insert(
                                "__chat_history__".to_owned(),
                                serde_json::to_string(&history)?,
                            );
                            variables.insert("__last_chat__".to_owned(), response);
                            ledger.log_action("AI_CHAT", &prompt);
                            *executed = true;
                        }
                        Err(error) => {
                            println!("{}", format!("❌ Chat Error: {}", error).red());
                            return Err(error);
                        }
                    }
                } else if function_name == "clear_chat" {
                    variables.remove("__chat_history__");
                    println!("🧹 Chat history cleared.");
                    ledger.log_action("AI_CHAT_CLEARED", "Chat history cleared.");
                    *executed = true;
                } else if function_name == "infer" {
                    let prompt = evaluated_args.join(" ");
                    println!("{} Contacting Groq AI...", "🧠".cyan().bold());
                    match call_groq(&prompt, false, current_persona.clone(), None).await {
                        Ok(response) => {
                            println!(
                                "{}",
                                format!("🤖 AI RESPONSE:\n{}", response).green().bold()
                            );
                            ledger.log_action("AI_INFERENCE", &response);
                        }
                        Err(error) => {
                            println!("{}", format!("❌ AI Error: {}", error).red());
                            ledger.log_action("AI_ERROR", &error.to_string());
                            return Err(error);
                        }
                    }
                    *executed = true;
                } else if function_name == "why" {
                    let prompt = evaluated_args.join(" ");
                    println!("{} Requesting Explainable AI...", "🧠".cyan().bold());
                    match call_groq(&prompt, true, current_persona.clone(), None).await {
                        Ok(response) => {
                            let parsed_response =
                                serde_json::from_str::<serde_json::Value>(&response).ok();
                            let answer = parsed_response
                                .as_ref()
                                .and_then(|value| value.get("answer"))
                                .and_then(serde_json::Value::as_str);
                            let reasoning = parsed_response
                                .as_ref()
                                .and_then(|value| value.get("reasoning"))
                                .and_then(serde_json::Value::as_str);

                            let (answer, reasoning) = match (answer, reasoning) {
                                (Some(answer), Some(reasoning)) => (answer, reasoning),
                                _ => {
                                    let mut parts = response.splitn(2, "--- REASONING ---");
                                    (
                                        parts.next().unwrap_or(&response).trim(),
                                        parts.next().unwrap_or("No reasoning provided.").trim(),
                                    )
                                }
                            };
                            println!("{}", format!("🤖 AI ANSWER:\n{}", answer).green().bold());
                            println!(
                                "{}",
                                format!("🧐 AI REASONING:\n{}", reasoning)
                                    .magenta()
                                    .italic()
                            );
                            ledger.log_action("AI_DECISION", answer);
                            ledger.log_action("AI_REASONING_PROOF", reasoning);
                        }
                        Err(error) => {
                            println!("{}", format!("❌ AI Error: {}", error).red());
                            ledger.log_action("AI_ERROR", &error.to_string());
                        }
                    }
                    *executed = true;
                } else if let Some((params, action_body)) = actions.get(function_name).cloned() {
                    if params.len() != evaluated_args.len() {
                        let error = format!(
                            "Action '{}' expects {} argument(s), but received {}.",
                            function_name,
                            params.len(),
                            evaluated_args.len()
                        );
                        println!("{}", format!("❌ Action Error: {}", error).red());
                        ledger.log_action("ACTION_ERROR", &error);
                        continue;
                    }

                    println!(
                        "{} {}",
                        "🚀 EXECUTING ACTION:".cyan().bold(),
                        function_name.yellow()
                    );
                    let mut local_variables = variables.clone();
                    for (parameter, value) in params.iter().zip(evaluated_args) {
                        local_variables.insert(parameter.clone(), value);
                    }
                    if let Some(return_value) = Box::pin(execute_block(
                        &action_body,
                        &mut local_variables,
                        actions,
                        ledger,
                        executed,
                    ))
                    .await?
                    {
                        println!(
                            "{} {}",
                            "↩️ ACTION RETURNED:".cyan().bold(),
                            return_value.green()
                        );
                        ledger.log_action("ACTION_RETURN", &return_value);
                    }
                } else {
                    match execute_builtin(function_name, &evaluated_args) {
                        Ok(result) => {
                            println!("{} {}", "⚙️ FUNCTION RESULT:".yellow(), result.cyan());
                            ledger.log_action("FUNCTION_RESULT", &result);
                            *executed = true;
                        }
                        Err(error) => {
                            println!("{}", format!("❌ Function Error: {}", error).red());
                            ledger.log_action("FUNCTION_ERROR", &error);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(None)
}


fn manifest() -> Result<(), Box<dyn Error>> {
    let tokens = read_tokens("main.ax")?;
    let ast = parse_tokens(&tokens).map_err(|msg| {
        io::Error::new(io::ErrorKind::InvalidData, format!("Syntax Error: {msg}"))
    })?;
    println!(
        "{}",
        "📜 Generating Capability Manifest (JSON)...".cyan().bold()
    );

    let Some(AstNode::Intent { name, requires, .. }) = ast.first() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "main.ax does not contain an intent",
        )
        .into());
    };

    let capabilities = requires
        .iter()
        .map(|capability| format!("\"{}\"", escape_json_string(capability)))
        .collect::<Vec<_>>()
        .join(", ");
    let json = format!(
        "{{\n  \"intent\": \"{}\",\n  \"capabilities\": [{}]\n}}",
        escape_json_string(name),
        capabilities
    );
    println!("{}", json.green());
    Ok(())
}

fn escape_json_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\u{08}' => escaped.push_str("\\b"),
            '\u{0C}' => escaped.push_str("\\f"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character if character <= '\u{1F}' => {
                use std::fmt::Write;
                write!(escaped, "\\u{:04x}", character as u32)
                    .expect("writing to a String cannot fail");
            }
            character => escaped.push(character),
        }
    }
    escaped
}

fn parse_expression(tokens: &[Token], position: &mut usize) -> Result<AstNode, String> {
    let mut left = parse_additive(tokens, position)?;

    loop {
        let (operator, operator_width) = match tokens.get(*position) {
            Some(Token::Symbol('>')) => {
                if matches!(tokens.get(*position + 1), Some(Token::Symbol('='))) {
                    (">=", 2)
                } else {
                    (">", 1)
                }
            }
            Some(Token::Symbol('<')) => {
                if matches!(tokens.get(*position + 1), Some(Token::Symbol('='))) {
                    ("<=", 2)
                } else {
                    ("<", 1)
                }
            }
            Some(Token::Symbol('='))
                if matches!(tokens.get(*position + 1), Some(Token::Symbol('='))) =>
            {
                ("==", 2)
            }
            Some(Token::Symbol('!'))
                if matches!(tokens.get(*position + 1), Some(Token::Symbol('='))) =>
            {
                ("!=", 2)
            }
            _ => break,
        };

        *position += operator_width;
        let right = parse_additive(tokens, position)?;
        left = AstNode::BinaryOp {
            left: Box::new(left),
            op: operator.to_owned(),
            right: Box::new(right),
        };
    }

    Ok(left)
}

fn parse_additive(tokens: &[Token], position: &mut usize) -> Result<AstNode, String> {
    let mut left = parse_term(tokens, position)?;

    while let Some(Token::Symbol(operator @ ('+' | '-'))) = tokens.get(*position) {
        let operator = operator.to_string();
        *position += 1;
        let right = parse_term(tokens, position)?;
        left = AstNode::BinaryOp {
            left: Box::new(left),
            op: operator,
            right: Box::new(right),
        };
    }

    Ok(left)
}

fn parse_term(tokens: &[Token], position: &mut usize) -> Result<AstNode, String> {
    let mut left = parse_primary(tokens, position)?;

    while let Some(Token::Symbol(operator @ ('*' | '/' | '%'))) = tokens.get(*position) {
        let operator = operator.to_string();
        *position += 1;
        let right = parse_primary(tokens, position)?;
        left = AstNode::BinaryOp {
            left: Box::new(left),
            op: operator,
            right: Box::new(right),
        };
    }

    Ok(left)
}

fn parse_primary(tokens: &[Token], position: &mut usize) -> Result<AstNode, String> {
    match tokens.get(*position) {
        Some(Token::String(value)) => {
            *position += 1;
            Ok(AstNode::StringLiteral(value.clone()))
        }
        Some(Token::Number(value)) => {
            *position += 1;
            Ok(AstNode::NumberLiteral(value.clone()))
        }
        Some(Token::Symbol('[')) => {
            *position += 1;
            let mut items = Vec::new();
            while !matches!(tokens.get(*position), Some(Token::Symbol(']'))) {
                if tokens.get(*position).is_none() {
                    return Err("expected ']' to close list literal".to_owned());
                }
                items.push(parse_expression(tokens, position)?);
                if matches!(tokens.get(*position), Some(Token::Symbol(','))) {
                    *position += 1;
                } else {
                    break;
                }
            }
            expect_symbol(tokens, position, ']')?;
            Ok(AstNode::ListLiteral(items))
        }
        Some(Token::Symbol('(')) => {
            *position += 1;
            let expression = parse_expression(tokens, position)?;
            expect_symbol(tokens, position, ')')?;
            Ok(expression)
        }
        Some(Token::Identifier(identifier)) => {
            let name = identifier.clone();
            *position += 1;

            if matches!(tokens.get(*position), Some(Token::Symbol('('))) {
                *position += 1;
                let mut args = Vec::new();
                if !matches!(tokens.get(*position), Some(Token::Symbol(')'))) {
                    loop {
                        args.push(parse_expression(tokens, position)?);
                        if matches!(tokens.get(*position), Some(Token::Symbol(','))) {
                            *position += 1;
                        } else {
                            break;
                        }
                    }
                }
                expect_symbol(tokens, position, ')')?;
                Ok(AstNode::FunctionCall { name, args })
            } else {
                Ok(AstNode::VarUsage(name))
            }
        }
        token => Err(format!(
            "expected expression, found {}",
            describe_token(token)
        )),
    }
}

fn parse_block(tokens: &[Token], position: &mut usize) -> Result<Vec<AstNode>, String> {
    let mut body = Vec::new();

    loop {
        match tokens.get(*position) {
            Some(Token::Symbol('}')) => {
                *position += 1;
                return Ok(body);
            }
            None => return Err("expected '}' to close block".to_owned()),
            _ => {}
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(keyword)) if keyword == "action")
        {
            *position += 1;
            let action_name = match tokens.get(*position) {
                Some(Token::Identifier(name)) => {
                    *position += 1;
                    name.clone()
                }
                token => {
                    return Err(format!(
                        "expected action name, found {}",
                        describe_token(token)
                    ));
                }
            };
            expect_symbol(tokens, position, '(')?;
            let mut params = Vec::new();
            if !matches!(tokens.get(*position), Some(Token::Symbol(')'))) {
                loop {
                    match tokens.get(*position) {
                        Some(Token::Identifier(parameter)) => {
                            params.push(parameter.clone());
                            *position += 1;
                        }
                        token => {
                            return Err(format!(
                                "expected action parameter, found {}",
                                describe_token(token)
                            ));
                        }
                    }
                    if matches!(tokens.get(*position), Some(Token::Symbol(','))) {
                        *position += 1;
                    } else {
                        break;
                    }
                }
            }
            expect_symbol(tokens, position, ')')?;
            expect_symbol(tokens, position, '{')?;
            body.push(AstNode::Action {
                name: action_name,
                params,
                body: parse_block(tokens, position)?,
            });
            continue;
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(keyword)) if keyword == "attempt")
        {
            *position += 1;
            expect_symbol(tokens, position, '{')?;
            let try_body = parse_block(tokens, position)?;

            let (catch_body, error_var) = if matches!(
                tokens.get(*position),
                Some(Token::Identifier(keyword)) if keyword == "catch"
            ) {
                *position += 1;
                let error_var = if let Some(Token::Identifier(name)) = tokens.get(*position) {
                    let name = name.clone();
                    *position += 1;
                    name
                } else {
                    "error".to_owned()
                };
                expect_symbol(tokens, position, '{')?;
                (parse_block(tokens, position)?, error_var)
            } else {
                (Vec::new(), "error".to_owned())
            };
            body.push(AstNode::Attempt {
                try_body,
                catch_body,
                error_var,
            });
            continue;
        }

        if let Some(Token::Identifier(variable_name)) = tokens.get(*position) {
            if matches!(tokens.get(*position + 1), Some(Token::Symbol('='))) {
                let variable_name = variable_name.clone();
                *position += 2;
                let value = parse_expression(tokens, position)?;
                expect_symbol(tokens, position, ';')?;
                body.push(AstNode::Assign {
                    name: variable_name,
                    value: Box::new(value),
                });
                continue;
            }
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(keyword)) if keyword == "while") {
            *position += 1;
            let condition = parse_expression(tokens, position)?;
            expect_symbol(tokens, position, '{')?;
            body.push(AstNode::While {
                condition: Box::new(condition),
                body: parse_block(tokens, position)?,
            });
            continue;
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(keyword)) if keyword == "parallel")
        {
            *position += 1;
            expect_symbol(tokens, position, '{')?;
            body.push(AstNode::Parallel(parse_block(tokens, position)?));
            continue;
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(keyword)) if keyword == "retry") {
            *position += 1;
            let count = match tokens.get(*position) {
                Some(Token::Number(value)) | Some(Token::Identifier(value)) => {
                    *position += 1;
                    value.clone()
                }
                token => {
                    return Err(format!(
                        "expected number or variable after retry, found {}",
                        describe_token(token)
                    ));
                }
            };
            if matches!(
                tokens.get(*position),
                Some(Token::Identifier(keyword)) if keyword == "times"
            ) {
                *position += 1;
            }
            expect_symbol(tokens, position, '{')?;
            body.push(AstNode::Retry {
                count,
                body: parse_block(tokens, position)?,
            });
            continue;
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(id)) if id == "bring") {
            *position += 1;
            let file_name = expect_string(tokens, position)?;
            expect_symbol(tokens, position, ';')?;
            body.push(AstNode::Bring(file_name));
            continue;
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(id)) if id == "let") {
            *position += 1;
            let variable_name = match tokens.get(*position) {
                Some(Token::Identifier(name)) => {
                    *position += 1;
                    name.clone()
                }
                _ => return Err("expected variable name after let".to_owned()),
            };
            expect_symbol(tokens, position, '=')?;
            let value = parse_expression(tokens, position)?;
            expect_symbol(tokens, position, ';')?;
            body.push(AstNode::VarDecl {
                name: variable_name,
                value: Box::new(value),
            });
            continue;
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(keyword)) if keyword == "return")
        {
            *position += 1;
            let expression = parse_expression(tokens, position)?;
            expect_symbol(tokens, position, ';')?;
            body.push(AstNode::Return(Box::new(expression)));
            continue;
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(id)) if id == "when") {
            *position += 1;
            let condition = parse_expression(tokens, position)?;
            if !matches!(
                &condition,
                AstNode::BinaryOp { op, .. }
                    if matches!(op.as_str(), "==" | "!=" | ">" | "<" | ">=" | "<=")
            ) {
                return Err("expected a comparison expression after 'when'".to_owned());
            }
            expect_symbol(tokens, position, '{')?;
            let when_body = parse_block(tokens, position)?;

            let otherwise = if matches!(
                tokens.get(*position),
                Some(Token::Identifier(keyword)) if keyword == "otherwise"
            ) {
                *position += 1;
                expect_symbol(tokens, position, '{')?;
                Some(parse_block(tokens, position)?)
            } else {
                None
            };
            body.push(AstNode::When {
                condition: Box::new(condition),
                body: when_body,
                otherwise,
            });
            continue;
        }

        if matches!(tokens.get(*position), Some(Token::Identifier(id)) if id == "repeat") {
            *position += 1;

            if let Some(Token::Identifier(item_name)) = tokens.get(*position) {
                let item_name = item_name.clone();
                *position += 1;
                if matches!(
                    tokens.get(*position),
                    Some(Token::Identifier(keyword)) if keyword == "in"
                ) {
                    *position += 1;
                    let list = parse_expression(tokens, position)?;
                    expect_symbol(tokens, position, '{')?;
                    body.push(AstNode::RepeatOver {
                        item_name,
                        list: Box::new(list),
                        body: parse_block(tokens, position)?,
                    });
                    continue;
                }
            }

            let count = match tokens.get(*position) {
                Some(Token::Number(value)) | Some(Token::Identifier(value)) => {
                    *position += 1;
                    value.clone()
                }
                token => {
                    return Err(format!(
                        "expected number, variable, or 'item in list' after repeat, found {}",
                        describe_token(token)
                    ));
                }
            };
            if matches!(
                tokens.get(*position),
                Some(Token::Identifier(keyword)) if keyword == "times"
            ) {
                *position += 1;
            }
            expect_symbol(tokens, position, '{')?;
            body.push(AstNode::Repeat {
                count,
                body: parse_block(tokens, position)?,
            });
            continue;
        }

        let function_name = match tokens.get(*position) {
            Some(Token::Identifier(name)) => {
                *position += 1;
                name.clone()
            }
            token => {
                return Err(format!(
                    "expected function name, found {}",
                    describe_token(token)
                ));
            }
        };
        expect_symbol(tokens, position, '(')?;
        let mut args = Vec::new();
        if !matches!(tokens.get(*position), Some(Token::Symbol(')'))) {
            loop {
                args.push(parse_expression(tokens, position)?);
                if matches!(tokens.get(*position), Some(Token::Symbol(','))) {
                    *position += 1;
                } else {
                    break;
                }
            }
        }
        expect_symbol(tokens, position, ')')?;
        expect_symbol(tokens, position, ';')?;
        body.push(AstNode::FunctionCall {
            name: function_name,
            args,
        });
    }
}

fn parse_tokens(tokens: &[Token]) -> Result<Vec<AstNode>, String> {
    let mut position = 0;
    let mut ast = Vec::new();

    while position < tokens.len() {
        expect_identifier(tokens, &mut position, "intent")?;
        let name = expect_string(tokens, &mut position)?;

        let mut requires = Vec::new();
        if matches!(
            tokens.get(position),
            Some(Token::Identifier(identifier)) if identifier == "requires"
        ) {
            position += 1;
            requires.push(expect_string(tokens, &mut position)?);
        }

        expect_symbol(tokens, &mut position, '{')?;
        let body = parse_block(tokens, &mut position)?;
        ast.push(AstNode::Intent {
            name,
            requires,
            body,
        });
    }
    Ok(ast)
}

fn expect_identifier(tokens: &[Token], position: &mut usize, expected: &str) -> Result<(), String> {
    match tokens.get(*position) {
        Some(Token::Identifier(id)) if id == expected => {
            *position += 1;
            Ok(())
        }
        token => Err(format!(
            "expected identifier '{expected}', found {}",
            describe_token(token)
        )),
    }
}

fn expect_string(tokens: &[Token], position: &mut usize) -> Result<String, String> {
    match tokens.get(*position) {
        Some(Token::String(val)) => {
            *position += 1;
            Ok(val.clone())
        }
        token => Err(format!("expected string, found {}", describe_token(token))),
    }
}

fn expect_symbol(tokens: &[Token], position: &mut usize, expected: char) -> Result<(), String> {
    match tokens.get(*position) {
        Some(Token::Symbol(sym)) if *sym == expected => {
            *position += 1;
            Ok(())
        }
        token => Err(format!(
            "expected '{expected}', found {}",
            describe_token(token)
        )),
    }
}

fn describe_token(token: Option<&Token>) -> String {
    token
        .map(Token::display)
        .unwrap_or_else(|| "end of file".to_owned())
}

fn read_tokens(path: &str) -> Result<Vec<Token>, Box<dyn Error>> {
    let content = std::fs::read_to_string(path)?;
    tokenize(&content).map_err(|msg| io::Error::new(io::ErrorKind::InvalidData, msg).into())
}

fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut chars = source.chars().peekable();
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut column = 1;

    while let Some(&character) = chars.peek() {
        if character == '\n' {
            line += 1;
            column = 1;
            chars.next();
        } else if character.is_whitespace() {
            column += 1;
            chars.next();
        } else if character == '/' {
            chars.next();
            column += 1;
            if chars.peek() == Some(&'/') {
                chars.next();
                column += 1;
                for c in chars.by_ref() {
                    if c == '\n' {
                        line += 1;
                        column = 1;
                        break;
                    } else {
                        column += 1;
                    }
                }
            } else {
                tokens.push(Token::Symbol('/'));
            }
        } else if character == '"' {
            let current_line = line;
            let current_col = column;
            chars.next();
            column += 1;
            let mut value = String::new();
            let mut closed = false;
            while let Some(next_c) = chars.next() {
                if next_c == '\n' {
                    line += 1;
                    column = 1;
                } else {
                    column += 1;
                }

                match next_c {
                    '"' => {
                        closed = true;
                        break;
                    }
                    '\\' => match chars.next() {
                        Some('n') => {
                            value.push('\n');
                            column += 1;
                        }
                        Some('r') => {
                            value.push('\r');
                            column += 1;
                        }
                        Some('t') => {
                            value.push('\t');
                            column += 1;
                        }
                        Some(esc) => {
                            value.push(esc);
                            column += 1;
                        }
                        None => return Err(format!("incomplete escape at line {line}, column {column}")),
                    },
                    other => value.push(other),
                }
            }
            if !closed {
                return Err(format!("Syntax Error: Expected '\"' at line {current_line}, column {current_col}"));
            }
            tokens.push(Token::String(value));
        } else if character.is_ascii_digit() {
            let mut number = String::new();
            while matches!(chars.peek(), Some(c) if c.is_ascii_digit()) {
                if let Some(c) = chars.next() {
                    number.push(c);
                    column += 1;
                }
            }
            if chars.peek() == Some(&'.') {
                let mut lookahead = chars.clone();
                lookahead.next();
                if matches!(lookahead.peek(), Some(c) if c.is_ascii_digit()) {
                    if let Some(dot) = chars.next() {
                        number.push(dot);
                        column += 1;
                    }
                    while matches!(chars.peek(), Some(c) if c.is_ascii_digit()) {
                        if let Some(c) = chars.next() {
                            number.push(c);
                            column += 1;
                        }
                    }
                }
            }
            tokens.push(Token::Number(number));
        } else if character.is_alphanumeric() || character == '_' {
            let mut id = String::new();
            while matches!(chars.peek(), Some(c) if c.is_alphanumeric() || *c == '_') {
                if let Some(c) = chars.next() {
                    id.push(c);
                    column += 1;
                }
            }
            tokens.push(Token::Identifier(id));
        } else {
            tokens.push(Token::Symbol(character));
            chars.next();
            column += 1;
        }
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        AstNode, IntentLedger, escape_json_string, evaluate_node, execute_block, execute_builtin,
        parse_tokens, recall_memory, remember_memory, tokenize,
    };

    #[test]
    fn parses_intent_capability_requirements() {
        let tokens =
            tokenize("intent \"User Lookup\" requires \"/db/users:read\" { give(\"ready\"); }")
                .unwrap();

        assert_eq!(
            parse_tokens(&tokens).unwrap(),
            vec![AstNode::Intent {
                name: "User Lookup".to_owned(),
                requires: vec!["/db/users:read".to_owned()],
                body: vec![AstNode::FunctionCall {
                    name: "give".to_owned(),
                    args: vec![AstNode::StringLiteral("ready".to_owned())],
                }],
            }]
        );
    }

    #[test]
    fn parses_intent_without_capability_requirements() {
        let tokens = tokenize("intent \"No permissions\" { give(\"ready\"); }").unwrap();

        let ast = parse_tokens(&tokens).unwrap();
        assert!(matches!(
            ast.first(),
            Some(AstNode::Intent { requires, .. }) if requires.is_empty()
        ));
    }

    #[test]
    fn parses_variable_declarations_and_usages() {
        let tokens = tokenize(
            "intent \"Variables\" { let user = \"Imran Khan\"; give(user); infer(\"hello\"); }",
        )
        .unwrap();

        assert_eq!(
            parse_tokens(&tokens).unwrap(),
            vec![AstNode::Intent {
                name: "Variables".to_owned(),
                requires: Vec::new(),
                body: vec![
                    AstNode::VarDecl {
                        name: "user".to_owned(),
                        value: Box::new(AstNode::StringLiteral("Imran Khan".to_owned())),
                    },
                    AstNode::FunctionCall {
                        name: "give".to_owned(),
                        args: vec![AstNode::VarUsage("user".to_owned())],
                    },
                    AstNode::FunctionCall {
                        name: "infer".to_owned(),
                        args: vec![AstNode::StringLiteral("hello".to_owned())],
                    },
                ],
            }]
        );
    }

    #[test]
    fn parses_bring_statements() {
        let tokens = tokenize("intent \"Imports\" { bring \"module.ax\"; }").unwrap();

        assert_eq!(
            parse_tokens(&tokens).unwrap(),
            vec![AstNode::Intent {
                name: "Imports".to_owned(),
                requires: Vec::new(),
                body: vec![AstNode::Bring("module.ax".to_owned())],
            }]
        );
    }

    #[tokio::test]
    async fn bring_executes_module_intents() {
        let module_path = std::env::temp_dir().join(format!(
            "bite-cli-module-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(
            &module_path,
            "intent \"Brought module\" { let brought_value = \"loaded\"; }",
        )
        .unwrap();

        let body = vec![AstNode::Bring(module_path.to_string_lossy().into_owned())];
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;
        let result = execute_block(
            &body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await;

        std::fs::remove_file(module_path).unwrap();
        result.unwrap();
        assert_eq!(
            variables.get("brought_value").map(String::as_str),
            Some("loaded")
        );
    }

    #[test]
    fn parses_numeric_literals_as_builtin_arguments() {
        let tokens =
            tokenize("intent \"Numbers\" { let token = random(1000, 9999); give(token); }")
                .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };

        assert!(matches!(
            body.first(),
            Some(AstNode::VarDecl { value, .. })
                if matches!(
                    value.as_ref(),
                    AstNode::FunctionCall { name, args }
                        if name == "random"
                            && matches!(args.as_slice(), [AstNode::NumberLiteral(min), AstNode::NumberLiteral(max)] if min == "1000" && max == "9999")
                )
        ));
    }

    #[test]
    fn parses_and_evaluates_binary_operators_with_precedence() {
        let tokens = tokenize(
            "intent \"Arithmetic\" {
                let result = 2 + 3 * 4;
                let grouped = (2 + 3) * 4;
                let comparison = grouped >= result;
                let joined = \"hello \" + \"world\";
                let decimal = 1.5 + 2.25;
                let modulo = 10 % 3;
                let not_equal = 1 != 2;
                let less_than = 1 < 2;
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let actions = HashMap::new();

        for statement in body {
            let AstNode::VarDecl { name, value } = statement else {
                panic!("expected variable declaration");
            };
            let result = evaluate_node(value, &mut variables, &actions).unwrap();
            variables.insert(name.clone(), result);
        }

        assert_eq!(variables.get("result").map(String::as_str), Some("14"));
        assert_eq!(variables.get("grouped").map(String::as_str), Some("20"));
        assert_eq!(
            variables.get("comparison").map(String::as_str),
            Some("true")
        );
        assert_eq!(
            variables.get("joined").map(String::as_str),
            Some("hello world")
        );
        assert_eq!(variables.get("decimal").map(String::as_str), Some("3.75"));
        assert_eq!(variables.get("modulo").map(String::as_str), Some("1"));
        assert_eq!(variables.get("not_equal").map(String::as_str), Some("true"));
        assert_eq!(variables.get("less_than").map(String::as_str), Some("true"));
    }

    #[test]
    fn parses_return_statements() {
        let tokens = tokenize(
            "intent \"Return\" {
                action answer(value) { return value % 2; }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        assert!(matches!(
            body.first(),
            Some(AstNode::Action { body, .. })
                if matches!(
                    body.first(),
                    Some(AstNode::Return(expression))
                        if matches!(expression.as_ref(), AstNode::BinaryOp { op, .. } if op == "%")
                )
        ));
    }

    #[test]
    fn parses_while_loops_and_variable_assignments() {
        let tokens = tokenize(
            "intent \"While\" {
                let count = 0;
                while count < 3 {
                    count = count + 1;
                }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        assert!(matches!(body.first(), Some(AstNode::VarDecl { name, .. }) if name == "count"));
        assert!(matches!(
            body.get(1),
            Some(AstNode::While {
                condition,
                body: loop_body
            }) if matches!(condition.as_ref(), AstNode::BinaryOp { op, .. } if op == "<")
                && matches!(loop_body.first(), Some(AstNode::Assign { name, .. }) if name == "count")
        ));
    }

    #[test]
    fn parses_parallel_and_retry_blocks() {
        let tokens = tokenize(
            "intent \"Concurrent control\" {
                parallel { give(\"first\"); give(\"second\"); }
                retry 2 times { assert(1 == 1, \"ok\"); }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        assert!(matches!(
            body.first(),
            Some(AstNode::Parallel(tasks)) if tasks.len() == 2
        ));
        assert!(matches!(
            body.get(1),
            Some(AstNode::Retry { count, body }) if count == "2" && body.len() == 1
        ));

        let invalid = tokenize("intent \"Invalid retry\" { retry { give(\"x\"); } }").unwrap();
        assert!(
            parse_tokens(&invalid)
                .unwrap_err()
                .contains("expected number or variable after retry")
        );
    }

    #[test]
    fn parses_attempt_and_catch_blocks_with_error_variable() {
        let tokens = tokenize(
            "intent \"Attempt\" {
                attempt { http_get(\"invalid\"); }
                catch problem { give(problem); }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        assert!(matches!(
            body.first(),
            Some(AstNode::Attempt {
                try_body,
                catch_body,
                error_var
            }) if error_var == "problem"
                && matches!(try_body.first(), Some(AstNode::FunctionCall { name, .. }) if name == "http_get")
                && matches!(catch_body.first(), Some(AstNode::FunctionCall { name, .. }) if name == "give")
        ));
    }

    #[test]
    fn binary_operations_report_division_by_zero_and_support_comparisons() {
        let actions = HashMap::new();
        let mut variables = HashMap::new();
        let division = AstNode::BinaryOp {
            left: Box::new(AstNode::NumberLiteral("10".to_owned())),
            op: "/".to_owned(),
            right: Box::new(AstNode::NumberLiteral("0".to_owned())),
        };
        assert_eq!(
            evaluate_node(&division, &mut variables, &actions),
            Err("Error: Division by zero.".to_owned())
        );

        for (left, operator, right, expected) in [
            ("4", ">", "3", "true"),
            ("3", "<", "4", "true"),
            ("3", ">=", "3", "true"),
            ("3", "<=", "4", "true"),
            ("3", "==", "4", "false"),
            ("3", "!=", "4", "true"),
        ] {
            let expression = AstNode::BinaryOp {
                left: Box::new(AstNode::NumberLiteral(left.to_owned())),
                op: operator.to_owned(),
                right: Box::new(AstNode::NumberLiteral(right.to_owned())),
            };
            assert_eq!(
                evaluate_node(&expression, &mut variables, &actions).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn parses_ai_expression_and_json_result_extraction() {
        let tokens = tokenize(
            "intent \"JSON pipeline\" {
                let ai_response = infer(\"Return JSON\");
                let verdict = json_get(ai_response, \"verdict\");
                let reason = json_get(ai_response, \"reason\");
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };

        assert!(matches!(
            body.first(),
            Some(AstNode::VarDecl { name, value })
                if name == "ai_response"
                    && matches!(
                        value.as_ref(),
                        AstNode::FunctionCall { name, .. } if name == "infer"
                    )
        ));
        assert!(matches!(
            body.get(1),
            Some(AstNode::VarDecl { value, .. })
                if matches!(
                    value.as_ref(),
                    AstNode::FunctionCall { name, args }
                        if name == "json_get" && matches!(args.first(), Some(AstNode::VarUsage(var)) if var == "ai_response")
                )
        ));
        assert!(matches!(body.get(2), Some(AstNode::VarDecl { .. })));
    }

    #[test]
    fn parses_nested_expressions_conditionals_and_repeats() {
        let tokens = tokenize(
            "intent \"Control flow\" {
                let greeting = concat(\"Hello, \", upper(\"world\"));
                when greeting == \"Hello, WORLD\" {
                    give(greeting);
                } otherwise {
                    give(\"No match\");
                }
                repeat 2 times {
                    give(\"again\");
                }
            }",
        )
        .unwrap();

        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        assert!(matches!(
            body.first(),
            Some(AstNode::VarDecl { value, .. })
                if matches!(
                    value.as_ref(),
                    AstNode::FunctionCall { name, args }
                        if name == "concat" && args.len() == 2
                )
        ));
        assert!(matches!(
            body.get(1),
            Some(AstNode::When {
                otherwise: Some(_),
                ..
            })
        ));
        assert!(matches!(body.get(2), Some(AstNode::Repeat { count, .. }) if count == "2"));
    }

    #[test]
    fn parses_when_greater_than_and_not_equal_conditions() {
        let tokens = tokenize(
            "intent \"Comparisons\" {
                let a = 10;
                let b = 25;
                when b > a { give(\"greater\"); }
                when a != 10 { give(\"not equal\"); }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };

        assert!(matches!(
            body.get(2),
            Some(AstNode::When { condition, .. })
                if matches!(condition.as_ref(), AstNode::BinaryOp { op, .. } if op == ">")
        ));
        assert!(matches!(
            body.get(3),
            Some(AstNode::When { condition, .. })
                if matches!(condition.as_ref(), AstNode::BinaryOp { op, .. } if op == "!=")
        ));
    }

    #[test]
    fn parses_list_literals_and_repeat_over_loops() {
        let tokens = tokenize(
            "intent \"List loop\" {
                repeat item in [\"one\", upper(\"two\"), \"three\"] {
                    give(item);
                }
                repeat 2 times {
                    give(\"again\");
                }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        assert!(matches!(
            body.first(),
            Some(AstNode::RepeatOver { item_name, list, body })
                if item_name == "item"
                    && matches!(
                        list.as_ref(),
                        AstNode::ListLiteral(items) if items.len() == 3
                    )
                    && body.len() == 1
        ));
        assert!(matches!(body.get(1), Some(AstNode::Repeat { count, .. }) if count == "2"));
    }

    #[test]
    fn parses_custom_actions_with_parameters_and_calls() {
        let tokens = tokenize(
            "intent \"Actions\" {
                action greet(name, suffix) {
                    give(concat(\"Hello \", name, suffix));
                }
                greet(\"Bunny\", \"!\");
            }",
        )
        .unwrap();

        assert_eq!(
            parse_tokens(&tokens).unwrap(),
            vec![AstNode::Intent {
                name: "Actions".to_owned(),
                requires: Vec::new(),
                body: vec![
                    AstNode::Action {
                        name: "greet".to_owned(),
                        params: vec!["name".to_owned(), "suffix".to_owned()],
                        body: vec![AstNode::FunctionCall {
                            name: "give".to_owned(),
                            args: vec![AstNode::FunctionCall {
                                name: "concat".to_owned(),
                                args: vec![
                                    AstNode::StringLiteral("Hello ".to_owned()),
                                    AstNode::VarUsage("name".to_owned()),
                                    AstNode::VarUsage("suffix".to_owned()),
                                ],
                            }],
                        }],
                    },
                    AstNode::FunctionCall {
                        name: "greet".to_owned(),
                        args: vec![
                            AstNode::StringLiteral("Bunny".to_owned()),
                            AstNode::StringLiteral("!".to_owned()),
                        ],
                    },
                ],
            }]
        );
    }

    #[tokio::test]
    async fn executes_custom_actions_with_local_parameters() {
        let tokens = tokenize(
            "intent \"Actions\" {
                action greet(name) {
                    give(concat(\"Hello \", name));
                }
                greet(\"Bunny\");
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        execute_block(
            body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await
        .unwrap();

        assert!(executed);
        assert!(variables.is_empty());
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Hello Bunny"))
        );
    }

    #[tokio::test]
    async fn set_persona_updates_execution_state_and_ledger() {
        let tokens = tokenize(
            "intent \"Persona\" {
                set_persona(\"You are a concise tutor.\");
                give(\"ready\");
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        execute_block(
            body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await
        .unwrap();

        assert_eq!(
            variables.get("__persona__").map(String::as_str),
            Some("You are a concise tutor.")
        );
        assert!(ledger.history.iter().any(|entry| {
            entry.contains("Action: PERSONA_CHANGED") && entry.contains("You are a concise tutor.")
        }));
    }

    #[tokio::test]
    async fn return_propagates_through_conditionals_and_loops_within_actions() {
        let tokens = tokenize(
            "intent \"Action return\" {
                action find(value) {
                    repeat 3 times {
                        when value == \"match\" {
                            return concat(\"found \", value);
                        }
                        give(\"loop continued\");
                    }
                    give(\"unreachable\");
                }
                find(\"match\");
                give(\"outer continued\");
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        assert_eq!(
            execute_block(
                body,
                &mut variables,
                &mut actions,
                &mut ledger,
                &mut executed
            )
            .await
            .unwrap(),
            None
        );

        assert!(ledger.history.iter().any(|entry| {
            entry.contains("Action: ACTION_RETURN") && entry.contains("found match")
        }));
        assert!(ledger.history.iter().any(|entry| {
            entry.contains("Action: GIVE_OUTPUT") && entry.contains("outer continued")
        }));
        assert!(
            !ledger
                .history
                .iter()
                .any(|entry| { entry.contains("loop continued") || entry.contains("unreachable") })
        );
    }

    #[tokio::test]
    async fn attempt_catches_http_errors_and_executes_catch_body() {
        let tokens = tokenize(
            "intent \"Catch HTTP error\" {
                attempt {
                    http_get(\"invalid\");
                    give(\"unreachable\");
                } catch problem {
                    give(problem);
                }
                give(\"continued\");
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        assert_eq!(
            execute_block(
                body,
                &mut variables,
                &mut actions,
                &mut ledger,
                &mut executed
            )
            .await
            .unwrap(),
            None
        );

        assert!(variables.contains_key("problem"));
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: EXCEPTION_CAUGHT"))
        );
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: GIVE_OUTPUT") && entry.contains("continued"))
        );
        assert!(!ledger.history.iter().any(|entry| {
            entry.contains("unreachable") || entry.contains("Action: HTTP_GET_SUCCESS")
        }));
    }

    #[tokio::test]
    async fn attempt_catches_http_post_errors() {
        let tokens = tokenize(
            "intent \"Catch HTTP POST error\" {
                attempt {
                    http_post(\"not a valid URL\", \"{}\");
                } catch problem {
                    give(problem);
                }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        execute_block(
            body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await
        .unwrap();

        assert!(variables.contains_key("problem"));
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: HTTP_POST_ERROR"))
        );
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: EXCEPTION_CAUGHT"))
        );
    }

    #[tokio::test]
    async fn while_updates_variables_interpolates_strings_and_asserts() {
        let tokens = tokenize(
            "intent \"While and assert\" {
                let count = 0;
                while count < 3 {
                    give(\"count={count}\");
                    count = count + 1;
                }
                assert(count == 3, \"loop completed\");
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        assert_eq!(
            execute_block(
                body,
                &mut variables,
                &mut actions,
                &mut ledger,
                &mut executed
            )
            .await
            .unwrap(),
            None
        );

        assert_eq!(variables.get("count").map(String::as_str), Some("3"));
        assert!(
            ledger.history.iter().any(|entry| {
                entry.contains("Action: GIVE_OUTPUT") && entry.contains("count=0")
            })
        );
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: ASSERTION_PASSED"))
        );
    }

    #[tokio::test]
    async fn failed_assertion_is_catchable() {
        let tokens = tokenize(
            "intent \"Assertion catch\" {
                attempt {
                    assert(1 == 2, \"expected failure\");
                } catch problem {
                    give(problem);
                }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        execute_block(
            body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await
        .unwrap();

        assert_eq!(
            variables.get("problem").map(String::as_str),
            Some("expected failure")
        );
        assert!(ledger.history.iter().any(|entry| {
            entry.contains("Action: ASSERTION_FAILED") && entry.contains("expected failure")
        }));
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: EXCEPTION_CAUGHT"))
        );
    }

    #[tokio::test]
    async fn retry_repeats_until_body_succeeds() {
        let tokens = tokenize(
            "intent \"Retry\" {
                let attempts = 0;
                retry 2 times {
                    attempts = attempts + 1;
                    assert(attempts > 1, \"first attempt should retry\");
                }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        execute_block(
            body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await
        .unwrap();

        assert_eq!(variables.get("attempts").map(String::as_str), Some("2"));
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: RETRY_FAILED"))
        );
    }

    #[tokio::test]
    async fn parallel_runs_all_tasks_and_propagates_failures_to_catch() {
        let root = std::env::temp_dir().join(format!(
            "bite-cli-parallel-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let first = root.join("first");
        let second = root.join("second");
        let source = format!(
            "intent \"Parallel\" {{
                parallel {{
                    make_dir(\"{}\");
                    make_dir(\"{}\");
                }}
                attempt {{
                    parallel {{ assert(1 == 2, \"parallel failure\"); }}
                }} catch problem {{
                    give(problem);
                }}
            }}",
            first.display().to_string().replace('\\', "/"),
            second.display().to_string().replace('\\', "/")
        );
        let tokens = tokenize(&source).unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        execute_block(
            body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await
        .unwrap();

        assert!(first.is_dir());
        assert!(second.is_dir());
        assert!(variables.contains_key("problem"));
        assert!(ledger.history.iter().any(|entry| {
            entry.contains("Action: PARALLEL_TASK_FAILED") && entry.contains("parallel failure")
        }));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn executes_repeat_over_each_list_item() {
        let tokens = tokenize(
            "intent \"List loop\" {
                repeat item in [\"one\", \"two\"] {
                    give(item);
                }
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        execute_block(
            body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await
        .unwrap();

        assert!(executed);
        assert_eq!(variables.get("item").map(String::as_str), Some("two"));
        assert_eq!(
            ledger
                .history
                .iter()
                .filter(|entry| entry.contains("Action: GIVE_OUTPUT"))
                .count(),
            2
        );
    }

    #[tokio::test]
    async fn executes_sleep_and_logs_invalid_durations() {
        let tokens = tokenize(
            "intent \"Sleep\" {
                sleep(\"0\");
                sleep(\"invalid\");
            }",
        )
        .unwrap();
        let ast = parse_tokens(&tokens).unwrap();
        let Some(AstNode::Intent { body, .. }) = ast.first() else {
            panic!("expected parsed intent");
        };
        let mut variables = HashMap::new();
        let mut actions = HashMap::new();
        let mut ledger = IntentLedger::new();
        let mut executed = false;

        execute_block(
            body,
            &mut variables,
            &mut actions,
            &mut ledger,
            &mut executed,
        )
        .await
        .unwrap();

        assert!(executed);
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: SLEEP"))
        );
        assert!(
            ledger
                .history
                .iter()
                .any(|entry| entry.contains("Action: SLEEP_ERROR"))
        );
    }

    #[test]
    fn builtins_evaluate_math_and_strings() {
        assert_eq!(
            execute_builtin("add", &["2".to_owned(), "3".to_owned()]).unwrap(),
            "5"
        );
        assert_eq!(
            execute_builtin("upper", &["hello".to_owned()]).unwrap(),
            "HELLO"
        );
        assert_eq!(
            execute_builtin("concat", &["a".to_owned(), "b".to_owned()]).unwrap(),
            "ab"
        );
        assert!(execute_builtin("add", &["invalid".to_owned(), "3".to_owned()]).is_err());
    }

    #[test]
    fn json_get_and_wait_builtins_return_expected_values() {
        assert_eq!(
            execute_builtin(
                "json_get",
                &[
                    r#"{"name":"Bunny","count":3}"#.to_owned(),
                    "name".to_owned()
                ]
            )
            .unwrap(),
            "Bunny"
        );
        assert_eq!(
            execute_builtin(
                "json_get",
                &[
                    r#"{"name":"Bunny","count":3}"#.to_owned(),
                    "count".to_owned()
                ]
            )
            .unwrap(),
            "3"
        );
        assert_eq!(
            execute_builtin("json_get", &["{}".to_owned(), "missing".to_owned()]).unwrap(),
            "[Error: Key 'missing' not found in JSON]"
        );
        assert_eq!(
            execute_builtin("wait", &["250".to_owned()]).unwrap(),
            "[Waited for 250ms]"
        );
    }

    #[test]
    fn string_builtins_split_lowercase_and_replace() {
        assert_eq!(
            execute_builtin("split", &["red,green,blue".to_owned()]).unwrap(),
            ["red", "green", "blue"].join("\u{1F}")
        );
        assert_eq!(
            execute_builtin("split", &["red|blue".to_owned(), "|".to_owned()]).unwrap(),
            ["red", "blue"].join("\u{1F}")
        );
        assert_eq!(
            execute_builtin("lower", &["BUNNY-OS".to_owned()]).unwrap(),
            "bunny-os"
        );
        assert_eq!(
            execute_builtin(
                "replace",
                &[
                    "hello world".to_owned(),
                    "world".to_owned(),
                    "Bunny".to_owned()
                ]
            )
            .unwrap(),
            "hello Bunny"
        );
    }

    #[test]
    fn new_string_numeric_date_and_shell_builtins_work() {
        assert_eq!(
            execute_builtin("contains", &["Bunny OS".to_owned(), "OS".to_owned()]).unwrap(),
            "true"
        );
        assert_eq!(
            execute_builtin(
                "substring",
                &["Bunny 🐰".to_owned(), "6".to_owned(), "1".to_owned()]
            )
            .unwrap(),
            "🐰"
        );
        assert_eq!(
            execute_builtin("min", &["2.5".to_owned(), "1.5".to_owned()]).unwrap(),
            "1.5"
        );
        assert_eq!(
            execute_builtin("max", &["2.5".to_owned(), "1.5".to_owned()]).unwrap(),
            "2.5"
        );
        assert_eq!(execute_builtin("round", &["2.6".to_owned()]).unwrap(), "3");

        let date = execute_builtin("date", &[]).unwrap();
        assert_eq!(date.len(), 19);
        assert_eq!(&date[4..5], "-");
        assert_eq!(&date[7..8], "-");
        assert_eq!(&date[10..11], " ");
        assert_eq!(&date[13..14], ":");
        assert_eq!(&date[16..17], ":");
        assert_eq!(
            execute_builtin("run_shell", &["echo BITE".to_owned()]).unwrap(),
            "BITE"
        );

        #[cfg(target_os = "windows")]
        {
            let system_info = execute_builtin(
                "run_shell",
                &[
                    "systeminfo | findstr /B /C:\"OS Name\" /C:\"OS Version\" /C:\"System Type\""
                        .to_owned(),
                ],
            )
            .unwrap();
            assert!(system_info.contains("OS Name:"));
            assert!(system_info.contains("OS Version:"));
            assert!(system_info.contains("System Type:"));
        }
    }

    #[test]
    fn environment_and_text_metadata_builtins_work() {
        assert_eq!(
            execute_builtin("env", &["BITE_TEST_VARIABLE_THAT_IS_UNSET".to_owned()]).unwrap(),
            "[Env 'BITE_TEST_VARIABLE_THAT_IS_UNSET' not set]"
        );
        assert_eq!(
            execute_builtin("trim", &["  Bunny OS \n".to_owned()]).unwrap(),
            "Bunny OS"
        );
        assert_eq!(
            execute_builtin("tally", &["Bunny".to_owned()]).unwrap(),
            "1"
        );
        assert!(execute_builtin("trim", &[]).is_err());
    }

    #[test]
    fn json_and_directory_builtins_work() {
        let json = execute_builtin("to_json", &["name".to_owned(), "Bunny".to_owned()]).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["name"], "Bunny");
        assert!(execute_builtin("to_json", &["only-key".to_owned()]).is_err());

        let path = std::env::temp_dir().join(format!(
            "bite-cli-directory-builtin-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = path.to_string_lossy().into_owned();
        let nested_path = std::path::Path::new(&path).join("nested");
        let nested_path = nested_path.to_string_lossy().into_owned();

        assert!(
            execute_builtin("make_dir", std::slice::from_ref(&nested_path))
                .unwrap()
                .contains("[Dir created:")
        );
        std::fs::write(
            std::path::Path::new(&nested_path).join("sample.txt"),
            "test",
        )
        .unwrap();

        let entries = execute_builtin("list_dir", std::slice::from_ref(&nested_path)).unwrap();
        assert_eq!(entries, "sample.txt");
        std::fs::remove_dir_all(path).unwrap();
        assert!(execute_builtin("list_dir", std::slice::from_ref(&nested_path)).is_err());
    }

    #[test]
    fn remember_and_recall_persist_values_and_report_failures() {
        let path = std::env::temp_dir().join(format!(
            "bite-cli-memory-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));

        assert_eq!(
            recall_memory(&path, "missing").unwrap(),
            "[Memory Not Found]"
        );
        assert_eq!(
            remember_memory(&path, "user", "Bunny").unwrap(),
            "[Memory Saved: user = Bunny]"
        );
        assert_eq!(recall_memory(&path, "user").unwrap(), "Bunny");
        remember_memory(&path, "user", "Axiom").unwrap();
        assert_eq!(recall_memory(&path, "user").unwrap(), "Axiom");
        assert_eq!(
            recall_memory(&path, "unknown").unwrap(),
            "[Memory Not Found]"
        );

        std::fs::write(&path, "not json").unwrap();
        assert!(remember_memory(&path, "key", "value").is_err());
        assert!(recall_memory(&path, "key").is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn embed_returns_valid_json_with_ten_dimensions() {
        let embedding = execute_builtin("embed", &[]).unwrap();
        let values: Vec<f64> = serde_json::from_str(&embedding).unwrap();

        assert_eq!(values.len(), 10);
        assert!(values.iter().all(|value| (-1.0..=1.0).contains(value)));
    }

    #[test]
    fn cosine_similarity_handles_valid_and_invalid_vectors() {
        assert_eq!(
            execute_builtin(
                "cosine_similarity",
                &["[1, 0]".to_owned(), "[1, 0]".to_owned()]
            )
            .unwrap(),
            "1.0000"
        );
        assert_eq!(
            execute_builtin(
                "cosine_similarity",
                &["[1, 0]".to_owned(), "[0, 1]".to_owned()]
            )
            .unwrap(),
            "0.0000"
        );
        assert_eq!(
            execute_builtin(
                "cosine_similarity",
                &["[0, 0]".to_owned(), "[3, 4]".to_owned()]
            )
            .unwrap(),
            "0.0000"
        );
        assert_eq!(
            execute_builtin(
                "cosine_similarity",
                &["[1]".to_owned(), "[1, 2]".to_owned()]
            )
            .unwrap_err(),
            "Error: Vector dimensions mismatch"
        );
        assert!(
            execute_builtin(
                "cosine_similarity",
                &["not json".to_owned(), "[1]".to_owned()]
            )
            .is_err()
        );
    }

    #[test]
    fn random_builtin_respects_range_and_validates_bounds() {
        let value = execute_builtin("random", &["4".to_owned(), "4".to_owned()]).unwrap();
        assert_eq!(value, "4");
        assert!(execute_builtin("random", &["5".to_owned(), "4".to_owned()]).is_err());
        assert!(execute_builtin("random", &["invalid".to_owned()]).is_err());
    }

    #[test]
    fn file_builtins_write_and_read_text() {
        let path = std::env::temp_dir().join(format!(
            "bite-cli-file-builtin-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = path.to_string_lossy().into_owned();

        let write_result =
            execute_builtin("write_file", &[path.clone(), "sample content".to_owned()]).unwrap();
        assert!(write_result.contains("[Success: Data written to"));
        assert_eq!(
            execute_builtin("read_file", std::slice::from_ref(&path)).unwrap(),
            "sample content"
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn escapes_json_control_characters_and_quotes() {
        assert_eq!(
            escape_json_string("quote: \" slash: \\ line:\n"),
            "quote: \\\" slash: \\\\ line:\\n"
        );
    }
}
