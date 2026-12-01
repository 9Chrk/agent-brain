//! Corpus de parité avec `hooks/guard.py` : chaque entrée (JSON du hook, code de sortie)
//! a été obtenue en exécutant `python3 hooks/guard.py` sur ce JSON. Un code 1 du script
//! (plantage Python sur entrée inattendue, non bloquant) est noté 0 (autoriser).

use super::{check, check_bytes};

/// (entrée stdin, code attendu : 2 = bloquer, 0 = autoriser)
const CORPUS: &[(&str, i32)] = &[
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.local"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.production"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.example"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.sample"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.template"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.dist"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.examples"}}"#, 2),
    // Durci (VK-92) : .env.example.local et redirections >/.env bloqués (rejetés au-delà de l'ancien guard.py).
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.example.local"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .env.example .env"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat '.env'"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "echo x>.env;ls"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ./sub/.env"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat .environment"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat foo.env"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat id_rsa"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat id_rsa.pub"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/id_ed25519"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat id_ecdsa.PUB"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat key.pem"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat server.key;"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat cert.pfx"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat keyboard.keys"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/config"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/known_hosts"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/known_hosts.old"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/foo.pub"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/id_rsa"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/authorized_keys"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.aws/credentials"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.codex/auth.json"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat credentials.json"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat service-account-prod.json"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat secrets.json"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat my-credentials.json"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/configx"}}"#, 2),
    // Durci (VK-92) : seul `config` exact (fin de jeton) est autorisé dans `.ssh/`.
    (r#"{"tool_name": "Bash", "tool_input": {"command": "cat ~/.ssh/config.bak"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf /"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf ./build"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf ~"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf ~/x"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -fr /"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf /tmp/x"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf .."}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf *"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf $HOME"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm --recursive --force /"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -r file"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "rm -rf /Users"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git push --force-with-lease"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git push -f origin main"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git push --force"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git push -f origin --force-with-lease"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git push --force-with-lease origin -f"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git push\n-f"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git push origin main"}}"#, 0),
    // Durci (VK-93) : drapeaux courts combinés contenant `-f` (ex. `-fx`, `-fu`, `-vf`) bloqués.
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git status && git push -fx"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git push origin main\ngit commit -f"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git reset --hard"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git reset --soft HEAD~1"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git clean -fd"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git clean -df"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git clean -n"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "git clean -xfd"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "DROP TABLE x"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "drop database y"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "TRUNCATE TABLE t"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "dd if=x of=/dev/sda"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "dd if=x of=out.img"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "mkfs.ext4 /dev/sda1"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "mkfs"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "supabase db reset"}}"#, 2),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "supabase db push"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "ls -la"}}"#, 0),
    (r#"{"tool_name": "Bash", "tool_input": {"command": "echo hello"}}"#, 0),
    (r#"{"tool_name": "Read", "tool_input": {"file_path": "/home/u/.env"}}"#, 2),
    (r#"{"tool_name": "Read", "tool_input": {"file_path": "/home/u/.env.example"}}"#, 0),
    (r#"{"tool_name": "Read", "tool_input": {"file_path": "/home/u/notes.md"}}"#, 0),
    (r#"{"tool_name": "Grep", "tool_input": {"pattern": "password"}}"#, 0),
    (r#"{"tool_name": "Grep", "tool_input": {"path": "/home/u/.ssh/id_rsa"}}"#, 2),
    (r#"{"tool_name": "WebFetch", "tool_input": {"url": "https://x.io/.env"}}"#, 2),
    (r#"{"tool_name": "NotebookEdit", "tool_input": {"notebook_path": "/a/secrets.json"}}"#, 2),
    (r#"{"tool_name": "Write", "tool_input": {"file_path": "/a/.env.local"}}"#, 2),
    (r#"{"tool_name": "Edit", "tool_input": {"file_path": "/a/.env.sample"}}"#, 0),
    (r#"{"tool_name": "Write", "tool_input": {"content": "DROP TABLE x"}}"#, 0),
    (r#"{"tool_name": "mcp__terminal__run_in_terminal", "tool_input": {"command": "git reset --hard"}}"#, 2),
    (r#"{"tool_name": "Other", "tool_input": {"command": "git reset --hard"}}"#, 2),
    (r#"{"tool_name": "Read", "tool_input": {"file_path": "/a/b.txt"}}"#, 0),
    (r#"{"tool_name": "Read", "tool_input": {"command": null}}"#, 0),
    (r#""#, 0),
    (r#"{}"#, 0),
    (r#"pas du json"#, 0),
    (r#"[1,2]"#, 0),
    (r#"{"tool_name":"Bash","tool_input":"cat .env"}"#, 0),
    (r#"{"tool_name":"Bash","tool_input":{"command":["cat",".env"]}}"#, 2),
    (r#"{"tool_name":"Bash","tool_input":{"command":null}}"#, 0),
    (r#"{"tool_name":"Bash","tool_input":{"command":"ls","file_path":".env"}}"#, 2),
    (r#"{"tool_name":"Bash","tool_input":{"command":"git push\n","pattern":"-f"}}"#, 0),
    (r#"{"tool_name":"Read","tool_input":{"file_path":"id_rsa\n"}}"#, 2),
    (r#"{"tool_input":{"command":"rm -rf /"}}"#, 2),
    // Surrogates isolés et nombres hors bornes : acceptés par json.loads, refusés par serde_json.
    (r#"{"tool_input":{"command":"cat .env #\ud800"}}"#, 2),
    (r#"{"tool_input":{"command":"cat .env #\udc00x"}}"#, 2),
    (r#"{"tool_input":{"command":"ls #\ud800"}}"#, 0),
    (r#"{"tool_input":{"command":"cat .env #😀"}}"#, 2),
    (r#"{"tool_input":{"command":"echo \\ud800 .env"}}"#, 2),
    (r#"{"x":1e400,"tool_input":{"command":"cat .env"}}"#, 2),
    (r#"{"x":1e400,"tool_name":"Bash","tool_input":{"command":"git reset --hard"}}"#, 2),
    (r#"{"x":1e400,"tool_input":{"command":"ls"}}"#, 0),
    (r#"{"tool_name":"Read","x":1e400,"tool_input":{"file_path":"/a/id_rsa"}}"#, 2),
];

#[test]
fn parite_avec_guard_py() {
    assert!(CORPUS.len() >= 60);
    let mut ecarts = vec![];
    for (input, attendu) in CORPUS {
        let obtenu = if check(input).is_some() { 2 } else { 0 };
        if obtenu != *attendu {
            ecarts.push(format!("{input} : attendu {attendu}, obtenu {obtenu}"));
        }
    }
    assert!(ecarts.is_empty(), "écarts de parité :\n{}", ecarts.join("\n"));
}

#[test]
fn messages_francais_sans_nom_de_personne() {
    let m = check(r#"{"tool_name":"Bash","tool_input":{"command":"git reset --hard"}}"#).unwrap();
    assert!(m.contains("Demande d'abord une confirmation explicite à l'utilisateur."));
    let m = check(r#"{"tool_name":"Read","tool_input":{"file_path":".env"}}"#).unwrap();
    assert!(m.contains("fichier sensible"));
}

#[test]
fn vk92_secret_access_bypasses_are_blocked() {
    let blocked = [
        // Multi-dot .env suffixes and non-exact example suffixes
        r#"{"tool_name":"Bash","tool_input":{"command":"cat .env.production.local"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cat .env.development.local"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cat .env.local.bak"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cat .env.example-prod"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cat .env.example.local"}}"#,
        // Shell redirection / substitution / brace expansion boundaries
        r#"{"tool_name":"Bash","tool_input":{"command":"cat <.env"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cat .env>/tmp/x"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"echo x>.env;ls"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"echo $(<.env)"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cp {.env,/tmp/x}"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"echo `cat .env`"}}"#,
        // Key extension with redirect
        r#"{"tool_name":"Bash","tool_input":{"command":"cat server.key>/tmp/x"}}"#,
        // .ssh directory access without trailing slash and traversal bypass
        r#"{"tool_name":"Grep","tool_input":{"path":"/home/user/.ssh"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cp -r ~/.ssh /tmp/out"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cp -r ~/.ssh config"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.ssh/config/../custom_key"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"cat ~/.ssh/known_hosts/../id_rsa"}}"#,
    ];
    for case in blocked {
        assert!(check(case).is_some(), "expected BLOCKED (2): {case}");
    }

    let allowed = [
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.env.example"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.env.sample"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.env.template"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.env.dist"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.ssh/config"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.ssh/known_hosts"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.ssh/known_hosts.old"}}"#,
        r#"{"tool_name":"Read","tool_input":{"file_path":"/home/user/.ssh/id_ed25519.pub"}}"#,
    ];
    for case in allowed {
        assert!(check(case).is_none(), "expected ALLOWED (0): {case}");
    }

    // Invalid UTF-8 bytes must fail-closed, never fail-open.
    let invalid_utf8_secret = b"{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"cat .env \xff\"}}";
    assert!(check_bytes(invalid_utf8_secret).is_some(), "invalid UTF-8 with .env must block");
    let invalid_utf8_safe = b"{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"echo \xff\"}}";
    assert!(check_bytes(invalid_utf8_safe).is_none(), "invalid UTF-8 without secret/destructive cmd allowed");
}

#[test]
fn vk93_destructive_command_bypasses_are_blocked() {
    let blocked = [
        // Git global flags before subcommand
        r#"{"tool_name":"Bash","tool_input":{"command":"git -C /repo reset --hard"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git -C /repo push --force"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git -C /repo clean -fd"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git --git-dir=.git push -f"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git --work-tree=/repo --no-pager reset --hard"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git -c core.hooksPath=/dev/null push -vf origin main"}}"#,
        // Combined short push force flags & separate git clean flags
        r#"{"tool_name":"Bash","tool_input":{"command":"git push -fu origin main"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git push -vf origin main"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git clean -f -d"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git clean -d -f"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git -C /repo clean -x -f -d"}}"#,
        // rm with separated flags, --no-preserve-root, --, and quoted/braced targets
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -r -f /"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -f -r ~"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -R -f /"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -rf -- /"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm --no-preserve-root -rf /"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -rf \"$HOME\""}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -rf \"${HOME}\""}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -r --force -- \"${HOME}/docs\""}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -rf /*"}}"#,
    ];
    for case in blocked {
        assert!(check(case).is_some(), "expected BLOCKED (2): {case}");
    }

    let allowed = [
        r#"{"tool_name":"Bash","tool_input":{"command":"git -C /repo push --force-with-lease"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git push --follow-tags origin main"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git -C /repo clean -n"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"git clean -d && ls -f"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -r -f ./build"}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -rf \"/tmp/safe-dir\""}}"#,
        r#"{"tool_name":"Bash","tool_input":{"command":"rm -r -- --force /"}}"#,
    ];
    for case in allowed {
        assert!(check(case).is_none(), "expected ALLOWED (0): {case}");
    }
}
