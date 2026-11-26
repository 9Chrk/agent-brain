// Données d'exemple du Cortex (backend simulé) : issues de la maquette « Obsidian Cortex ».
// Dans l'app, l'Accueil dérive ses domaines des coffres réels (`cortexFromVaults`).
import type { CortexData, CortexDomain } from "../features/dashboard/cortex/graph";

const DOMAINS: CortexDomain[] = [
      {
        id: 'personal',
        name: 'PersonalVault',
        short: 'PersonalVault',
        regionLabel: 'Frontal-Pariétal D.',
        side: 1,
        hubs: [
          {
            id: 'daily',
            label: 'Daily/2026-11-26',
            short: 'Daily/2026-11-26',
            dir: [0.58, 0.52, 0.62],
            excerpt: 'Synthèse de la journée : finalisation de l’architecture pointilliste du Cortex Obsidian, revue des hooks Claude Code et préparation du cours de théorie de l’information.',
            tags: ['#daily', '#cortex', '#focus'],
            sync: 'Il y a 2 min',
            edits: '+24 éditions'
          },
          {
            id: 'meetings',
            label: 'Meetings',
            short: 'Meetings',
            dir: [0.76, 0.50, 0.36],
            excerpt: 'Comptes-rendus d’échanges techniques, décisions d’architecture et points hebdomadaires avec les pairs sur les outils partagés.',
            tags: ['#meetings', '#notes', '#decisions'],
            sync: 'Il y a 18 min',
            edits: '+12 éditions'
          },
          {
            id: 'writing',
            label: 'Writing',
            short: 'Writing',
            dir: [0.78, 0.14, 0.58],
            excerpt: 'Brouillons d’essais techniques, structuration de notes permanentes et formalisation de concepts d’algorithmique.',
            tags: ['#writing', '#evergreen', '#markdown'],
            sync: 'Il y a 41 min',
            edits: '+16 éditions'
          },
          {
            id: 'projects',
            label: 'Projects',
            short: 'Projects',
            dir: [0.54, 0.72, 0.22],
            excerpt: 'Tableau maître des projets actifs : AgentMemory, automatisation LIC Flex, scripts système macOS et déploiement Home Lab.',
            tags: ['#projects', '#roadmap', '#active'],
            sync: 'Il y a 9 min',
            edits: '+31 éditions'
          },
          {
            id: 'idees',
            label: 'Idées',
            short: 'Idées',
            dir: [0.34, 0.84, 0.38],
            excerpt: 'Capture rapide d’intuitions, architectures expérimentales d’interfaces spatiales et pistes d’automatisation.',
            tags: ['#inbox', '#idees'],
            sync: 'Il y a 1 h',
            edits: '+9 éditions'
          },
          {
            id: 'journal',
            label: 'Journal',
            short: 'Journal',
            dir: [0.40, 0.86, -0.20],
            excerpt: 'Rétrospectives hebdomadaires, suivi de cadence académique et bilans de concentration.',
            tags: ['#journal', '#review'],
            sync: 'Hier',
            edits: '+7 éditions'
          },
          {
            id: 'lectures',
            label: 'Lectures',
            short: 'Lectures',
            dir: [0.64, 0.68, -0.32],
            excerpt: 'Fiches de lecture, papiers fondateurs (Shannon 1948, Lempel & Ziv 1977) et extraits annotés.',
            tags: ['#lectures', '#papers'],
            sync: 'Il y a 3 h',
            edits: '+11 éditions'
          }
        ],
        satellites: [
          'Daily/2026-11-25', 'Daily/2026-11-24', 'Daily/2026-11-23', 'Daily/2026-11-21',
          'Weekly/2026-W48', 'Weekly/2026-W47', 'Inbox/Captures', 'Notes/Méthode Zettelkasten',
          'Notes/Graphe Sémantique', 'Meetings/Revue LIC', 'Meetings/Binôme INFO', 'Meetings/Architecture MCP',
          'Writing/Design Minimaliste', 'Writing/Systèmes Autonomes', 'Writing/Notes Permanentes',
          'Projects/Obsidian Cortex', 'Projects/Backlog 2026', 'Projects/Idées WebGL',
          'Idées/Raccourcis Clavier', 'Idées/CLI Personnel', 'Idées/Indexation Locale',
          'Lectures/A Mathematical Theory', 'Lectures/Designing Data-Intensive', 'Lectures/Clean Architecture',
          'Journal/Novembre 2026', 'Journal/Objectifs Q4', 'Templates/Daily', 'Templates/CourseNote',
          'MOC/Index Principal', 'MOC/Informatique', 'MOC/Outils', 'Archives/2025-Q4',
          'Checklist/Examens', 'Checklist/Release', 'Snippets/Markdown', 'Snippets/Dataview',
          'People/Binôme ULB', 'People/Groupe Labo', 'Places/Campus Plaine', 'Places/LIC Solbosch',
          'Audio/Podcasts Tech', 'Audio/Conférences', 'Refs/Shortcuts macOS', 'Refs/Typographie'
        ]
      },
      {
        id: 'agent',
        name: 'AgentMemory',
        short: 'AgentMemory',
        regionLabel: 'Cortex Préfrontal',
        side: -1,
        hubs: [
          {
            id: 'claude-code',
            label: 'Claude Code',
            short: 'Claude Code',
            dir: [-0.36, 0.34, 0.88],
            excerpt: 'Configuration de l’environnement Claude Code, règles CLAUDE.md, permissions shell et liaison bidirectionnelle avec le coffre Obsidian.',
            tags: ['#claude-code', '#agent', '#config'],
            sync: 'Il y a 6 min',
            edits: '+29 éditions'
          },
          {
            id: 'codex',
            label: 'Codex',
            short: 'Codex',
            dir: [0.34, 0.14, 0.92],
            excerpt: 'Orchestration des tâches autonomes Codex CLI, isolation de branches Git et partage de contexte via AgentMemory.',
            tags: ['#codex', '#multi-agent'],
            sync: 'Il y a 14 min',
            edits: '+19 éditions'
          },
          {
            id: 'mcp-hooks',
            label: 'MCP & Hooks',
            short: 'MCP & Hooks',
            dir: [0.22, 0.56, 0.78],
            excerpt: 'Serveurs MCP locaux, vérifications automatiques d’état et pipelines de synchronisation entre PersonalVault et AgentMemory.',
            tags: ['#mcp', '#hooks', '#automation'],
            sync: 'Il y a 5 min',
            edits: '+22 éditions'
          },
          {
            id: 'pretooluse',
            label: 'PreToolUse',
            short: 'PreToolUse',
            dir: [-0.24, 0.62, 0.74],
            excerpt: 'Scripts de validation PreToolUse garantissant l’intégrité des commandes shell, le logging local et la sécurité des dépôts.',
            tags: ['#hooks', '#pretooluse', '#security'],
            sync: 'Il y a 27 min',
            edits: '+14 éditions'
          },
          {
            id: 'prompts',
            label: 'Prompts',
            short: 'Prompts',
            dir: [-0.48, -0.02, 0.86],
            excerpt: 'Bibliothèque de prompts système structurés pour la revue de code, les preuves mathématiques et la synthèse de cours.',
            tags: ['#prompts', '#patterns'],
            sync: 'Il y a 2 h',
            edits: '+10 éditions'
          },
          {
            id: 'contexte',
            label: 'Contexte',
            short: 'Contexte',
            dir: [0.24, -0.16, 0.92],
            excerpt: 'Graphe de mémoire persistante entre sessions, conventions locales `/Users/Jawad` et résumés d’état projet.',
            tags: ['#memory', '#context'],
            sync: 'Il y a 11 min',
            edits: '+17 éditions'
          }
        ],
        satellites: [
          'AgentMemory/CLAUDE.md', 'AgentMemory/AGENTS.md', 'AgentMemory/Sync-Loop', 'AgentMemory/Healthcheck',
          'MCP/Obsidian-Server', 'MCP/Filesystem-Bridge', 'MCP/Git-Status', 'MCP/Schema-Validation',
          'Hooks/PreToolUse-Guard', 'Hooks/PostCommit-Index', 'Hooks/Session-Summary', 'Hooks/Vault-Lint',
          'Codex/Sandbox-Rules', 'Codex/Diff-Workflow', 'Codex/Task-Queue', 'Codex/ASCII-Theme',
          'Prompts/Code-Review', 'Prompts/Math-Proofs', 'Prompts/Refactor-Clean', 'Prompts/Debug-Shell',
          'Contexte/Active-Tasks', 'Contexte/Conventions-Zsh', 'Contexte/Node-Toolchain', 'Contexte/Python-Env',
          'Logs/Agent-Traces', 'Logs/Hook-Latency', 'Logs/Sync-Metrics', 'Eval/Benchmarks',
          'Eval/Token-Budget', 'Eval/Memory-Recall', 'Patterns/Tool-Chaining', 'Patterns/Guardrails',
          'Patterns/Subagents', 'Patterns/Structured-IO', 'Config/Settings-JSON', 'Config/Env-Paths',
          'Docs/Architecture-Agents', 'Docs/Onboarding-Vault', 'Docs/Sync-Protocol', 'Docs/ASCII-UI'
        ]
      },
      {
        id: 'ulb',
        name: 'ULB · Sciences Info',
        short: 'ULB',
        regionLabel: 'Pariétal-Temporal G.',
        side: -1,
        hubs: [
          {
            id: 'ulb-root',
            label: 'ULB/INFO-F',
            short: 'ULB/INFO-F',
            dir: [-0.66, 0.62, -0.10],
            excerpt: 'Index académique central synchronisé depuis `/Users/Jawad/Documents/ULB - Sciences Informatiques` : 931 notes réparties sur 642 sous-dossiers.',
            tags: ['#ulb', '#sciences-info', '#index'],
            sync: 'Il y a 4 min',
            edits: '+38 éditions'
          },
          {
            id: 'theorie-info',
            label: 'Théorie Info',
            short: 'Théorie Info',
            dir: [-0.52, 0.72, 0.24],
            excerpt: 'Entropie de Shannon, bornes d’entropie, inégalité de Gibbs, capacité de canal binaire symétrique et théorèmes de codage.',
            tags: ['#info-theory', '#entropie', '#ulb'],
            sync: 'Il y a 12 min',
            edits: '+27 éditions'
          },
          {
            id: 'huffman',
            label: 'Huffman & Shannon',
            short: 'Huffman & Shannon',
            dir: [-0.82, 0.28, 0.26],
            excerpt: 'Inégalité de Kraft, théorème de McMillan, codes préfixes optimaux, construction d’arbres de Huffman et redondance moyenne.',
            tags: ['#huffman', '#kraft', '#mcmillan'],
            sync: 'Il y a 34 min',
            edits: '+21 éditions'
          },
          {
            id: 'crypto',
            label: 'Cryptographie',
            short: 'Cryptographie',
            dir: [-0.90, -0.22, 0.14],
            excerpt: 'Chiffrement par blocs (AES, modes CBC/CTR/GCM), chiffrement par flot, cryptographie asymétrique (RSA, Diffie-Hellman) et sécurité sémantique.',
            tags: ['#crypto', '#ciphers', '#ulb'],
            sync: 'Il y a 50 min',
            edits: '+19 éditions'
          },
          {
            id: 'preuves-graphes',
            label: 'Preuves & Graphes',
            short: 'Preuves & Graphes',
            dir: [-0.68, 0.44, -0.44],
            excerpt: 'Preuves par contraposition, heuristiques admissibles et consistantes (A*), parcours de graphes et complexité asymptotique.',
            tags: ['#graphes', '#heuristiques', '#preuves'],
            sync: 'Il y a 1 h',
            edits: '+15 éditions'
          },
          {
            id: 'lempel-ziv',
            label: 'Lempel-Ziv',
            short: 'Lempel-Ziv',
            dir: [-0.86, -0.14, -0.34],
            excerpt: 'Algorithmes de compression sans perte LZ77, LZ78 et LZW, fenêtres glissantes, dictionnaires adaptatifs et taux asymptotique.',
            tags: ['#compression', '#lz77', '#lzw'],
            sync: 'Hier',
            edits: '+13 éditions'
          }
        ],
        satellites: [
          'INFO/Inégalité-de-Kraft', 'INFO/Théorème-McMillan', 'INFO/Inégalité-de-Gibbs', 'INFO/Bornes-Entropie',
          'INFO/Canal-Binaire-Sym', 'INFO/Capacité-Canal', 'INFO/Information-Mutuelle', 'INFO/Divergence-KL',
          'INFO/Codage-Arithmétique', 'INFO/Codes-Préfixes', 'INFO/LZ77-Fenêtre', 'INFO/LZ78-Dictionnaire',
          'INFO/LZW-Implémentation', 'INFO/Entropie-Conditionnelle', 'CRYPTO/AES-Rijndael', 'CRYPTO/Modes-Opération',
          'CRYPTO/Stream-Ciphers', 'CRYPTO/One-Time-Pad', 'CRYPTO/RSA-Arithmétique', 'CRYPTO/Diffie-Hellman',
          'CRYPTO/Signatures-Ed25519', 'CRYPTO/Fonctions-Hachage', 'CRYPTO/MAC-HMAC', 'ALGO/Heuristique-Consistante',
          'ALGO/A-Star-Optimalité', 'ALGO/Dijkstra-Tas', 'ALGO/Arbres-Couvrants', 'ALGO/Programmation-Dynamique',
          'MATH/Preuve-Contraposition', 'MATH/Preuve-Absurde', 'MATH/Induction-Forte', 'MATH/Combinatoire',
          'MATH/Probabilités-Discrètes', 'MATH/Chaînes-Markov', 'SYS/Architecture-OS', 'SYS/Mémoire-Virtuelle',
          'SYS/Concurrence-Mutex', 'RESEAU/TCP-Congestion', 'RESEAU/TLS-Handshake', 'RESEAU/DNS-Résolution',
          'DB/Algèbre-Relationnelle', 'DB/Index-B-Tree', 'ULB/Calendrier-TP', 'ULB/Annales-Examens',
          'ULB/Fiches-Révision', 'ULB/Syntheses-BA3', 'ULB/Index-642-Dossiers'
        ]
      },
      {
        id: 'projets',
        name: 'Projets & Outils',
        short: 'Projets',
        regionLabel: 'Temporal D.',
        side: 1,
        hubs: [
          {
            id: 'flex-lic',
            label: 'Flex LIC',
            short: 'Flex LIC',
            dir: [0.92, -0.22, 0.22],
            excerpt: 'Automatisation de réservation de salles au LIC de l’ULB sur la plateforme IBSS Flex : gestion des créneaux, auth et interface partagée.',
            tags: ['#flex-lic', '#ulb', '#automation'],
            sync: 'Il y a 7 min',
            edits: '+33 éditions'
          },
          {
            id: 'tampermonkey',
            label: 'Tampermonkey',
            short: 'Tampermonkey',
            dir: [0.90, -0.34, -0.08],
            excerpt: 'Userscripts navigateur injectés sur le portail Flex pour pré-remplissage rapide, observation DOM et déclenchement synchronisé.',
            tags: ['#userscript', '#tampermonkey', '#dom'],
            sync: 'Il y a 29 min',
            edits: '+18 éditions'
          },
          {
            id: 'oauth-refresh',
            label: 'OAuth Refresh',
            short: 'OAuth Refresh',
            dir: [0.84, -0.14, -0.36],
            excerpt: 'Renouvellement automatisé des jetons d’accès IBSS Flex via Node.js (`test-refresh.mjs`) avec rotation silencieuse avant expiration.',
            tags: ['#oauth', '#nodejs', '#api'],
            sync: 'Il y a 15 min',
            edits: '+20 éditions'
          },
          {
            id: 'playwright-cli',
            label: 'Playwright CLI',
            short: 'Playwright CLI',
            dir: [0.86, 0.08, -0.24],
            excerpt: 'Monitoring continu et exécution headless via Playwright CLI pour scénarios planifiés sans intervention manuelle.',
            tags: ['#playwright', '#headless', '#cli'],
            sync: 'Il y a 54 min',
            edits: '+14 éditions'
          },
          {
            id: 'vercel-edge',
            label: 'Vercel Edge',
            short: 'Vercel Edge',
            dir: [0.78, -0.34, 0.34],
            excerpt: 'Fonctions serverless Vercel déployées pour exposer les utilitaires web partagés et exécuter les tâches cron légères.',
            tags: ['#vercel', '#serverless', '#edge'],
            sync: 'Il y a 2 h',
            edits: '+11 éditions'
          },
          {
            id: 'scripts-zsh',
            label: 'Scripts Zsh',
            short: 'Scripts Zsh',
            dir: [0.76, 0.12, 0.14],
            excerpt: 'Boîte à outils terminal macOS (Zsh, Python, Node, Git) : synchronisation de cours, alias rapides et inspection de logs.',
            tags: ['#zsh', '#macos', '#devtools'],
            sync: 'Il y a 45 min',
            edits: '+16 éditions'
          }
        ],
        satellites: [
          'LIC/IBSS-Endpoints', 'LIC/Creneaux-Salles', 'LIC/UI-Amis', 'LIC/Payload-Booking',
          'LIC/Rate-Limits', 'LIC/Retry-Policy', 'Node/test-refresh.mjs', 'Node/Token-Store',
          'Node/JWT-Decode', 'Node/Fetch-Headers', 'Userscript/Flex-Helper', 'Userscript/DOM-Observer',
          'Userscript/Hotkey-Book', 'Userscript/Toast-UI', 'Playwright/Session-State', 'Playwright/Headless-Cron',
          'Playwright/Selectors', 'Playwright/Trace-Viewer', 'Vercel/API-Routes', 'Vercel/Cron-Config',
          'Vercel/Env-Secrets', 'Vercel/Edge-Cache', 'Zsh/Dotfiles', 'Zsh/Sync-ULB-Obsidian',
          'Zsh/Git-Aliases', 'Zsh/MacBook-Pro-Setup', 'Python/PDF-Parser', 'Python/Markdown-Indexer',
          'Python/Note-Graph-Audit', 'Web/ThreeJS-Shaders', 'Web/SVG-Reticle', 'Web/Apple-Tokens',
          'API/Webhook-Notifier', 'API/Auth-Middleware', 'Debug/CORS-Proxy', 'Debug/HAR-Inspect',
          'Tools/ripgrep-Config', 'Tools/jq-Recipes', 'Tools/tmux-Layouts'
        ]
      },
      {
        id: 'sync',
        name: 'Sync & Infra',
        short: 'Sync',
        regionLabel: 'Occipital & Cervelet',
        side: 0,
        hubs: [
          {
            id: 'github-9chrk',
            label: 'GitHub 9Chrk',
            short: 'GitHub 9Chrk',
            dir: [0.30, 0.24, -0.92],
            excerpt: 'Dépôts Git privés et publics sous `9Chrk` : sauvegarde versionnée des coffres Obsidian, hooks multi-agents et scripts d’automatisation.',
            tags: ['#github', '#9chrk', '#git'],
            sync: 'Il y a 3 min',
            edits: '+26 éditions'
          },
          {
            id: 'homelab-rpi5',
            label: 'Homelab RPi5',
            short: 'Homelab RPi5',
            dir: [-0.34, 0.22, -0.92],
            excerpt: 'Architecture serveur domestique silencieux basse consommation (Raspberry Pi 5 8 Go / mini-PC) pour tâches persistantes 24/7.',
            tags: ['#homelab', '#rpi5', '#selfhosted'],
            sync: 'Il y a 22 min',
            edits: '+23 éditions'
          },
          {
            id: 'sync-vault',
            label: 'Sync Vault',
            short: 'Sync Vault',
            dir: [0.18, -0.02, -0.96],
            excerpt: 'Pipeline automatisé indexant les 931 notes et 642 dossiers locaux directement dans Obsidian avec résolution propre des conflits.',
            tags: ['#sync', '#obsidian', '#cron'],
            sync: 'Il y a 1 min',
            edits: '+35 éditions'
          },
          {
            id: 'jellyfin',
            label: 'Jellyfin',
            short: 'Jellyfin',
            dir: [-0.52, -0.58, -0.62],
            part: 'cerebellum',
            excerpt: 'Déploiement serveur média auto-hébergé (Jellyfin / Plex), transcodage matériel et organisation de la médiathèque NAS.',
            tags: ['#jellyfin', '#media', '#homelab'],
            sync: 'Hier',
            edits: '+8 éditions'
          },
          {
            id: 'vpn-local',
            label: 'VPN Local',
            short: 'VPN Local',
            dir: [0.52, -0.56, -0.64],
            part: 'cerebellum',
            excerpt: 'Accès distant chiffré au réseau domestique (WireGuard / Tailscale) pour piloter le Home Lab en mobilité depuis le MacBook Pro.',
            tags: ['#vpn', '#wireguard', '#network'],
            sync: 'Il y a 3 h',
            edits: '+12 éditions'
          },
          {
            id: 'backups',
            label: 'Backups',
            short: 'Backups',
            dir: [0.0, -0.82, -0.42],
            part: 'brainstem',
            excerpt: 'Stratégie de sauvegarde 3-2-1 automatisée : snapshots chiffrés locaux, réplication NAS et miroirs Git horodatés.',
            tags: ['#backups', '#nas', '#reliability'],
            sync: 'Il y a 14 min',
            edits: '+15 éditions'
          }
        ],
        satellites: [
          'Git/Auto-Commit-Daemon', 'Git/SSH-Keys', 'Git/Ignore-Rules', 'Git/Submodules',
          'RPi5/NVMe-HAT', 'RPi5/Cooling-Silent', 'RPi5/Power-Budget', 'RPi5/MiniPC-Compare',
          'Docker/Compose-Stack', 'Docker/Reverse-Proxy', 'Docker/Watchtower', 'Docker/Network-Bridge',
          'NAS/Storage-Pool', 'NAS/SMART-Alerts', 'NAS/SMB-macOS', 'NAS/Snapshots',
          'VPN/WireGuard-Peers', 'VPN/DNS-Local', 'VPN/Split-Tunnel', 'VPN/Firewall-UFW',
          'Sync/Folder-Watcher', 'Sync/Diff-Logs', 'Sync/Obsidian-URI', 'Sync/Conflict-Merge',
          'Media/Jellyfin-Hardware', 'Media/Plex-Compare', 'Media/Metadata-Sync', 'Media/Library-Tree',
          'Backup/Restic-Repo', 'Backup/Verify-Cron', 'Backup/Offsite-Mirror', 'Backup/Recovery-Test',
          'Monitor/Uptime-Kuma', 'Monitor/Temp-CPU', 'Monitor/Disk-IO', 'Monitor/Systemd-Timers',
          'Infra/SSH-Config', 'Infra/Static-IPs', 'Infra/Wake-On-LAN', 'Infra/TLS-Certs',
          'Infra/Zero-Downtime', 'Infra/Log-Rotate', 'Infra/Mac-Sync-Agent', 'Infra/Cron-Schedule',
          'Infra/Kernel-Tuning', 'Infra/Health-Report', 'Infra/Power-Loss-UPS', 'Infra/Port-Map',
          'Infra/Inventory', 'Infra/Runbook', 'Infra/Audit-Log', 'Infra/Metrics-Export',
          'Infra/Boot-Check', 'Infra/Ansible-Draft', 'Infra/Secrets-Vault', 'Infra/Net-Diag',
          'Infra/Backup-Keys', 'Infra/Cloudflare-Tunnel', 'Infra/Storage-Quota'
        ]
      }
    ];

const BRIDGES: [string, string][] = [
        // PersonalVault (6 voisins directs riches autour de Daily/2026-11-26!)
        ['daily', 'meetings'],
        ['daily', 'writing'],
        ['daily', 'projects'],
        ['daily', 'mcp-hooks'],
        ['daily', 'flex-lic'],
        ['daily', 'theorie-info'],
        ['meetings', 'projects'],
        ['meetings', 'writing'],
        ['writing', 'idees'],
        ['writing', 'lectures'],
        ['projects', 'idees'],
        ['projects', 'journal'],
        ['journal', 'lectures'],

        // AgentMemory
        ['claude-code', 'codex'],
        ['claude-code', 'mcp-hooks'],
        ['claude-code', 'pretooluse'],
        ['claude-code', 'prompts'],
        ['codex', 'contexte'],
        ['codex', 'mcp-hooks'],
        ['mcp-hooks', 'pretooluse'],
        ['prompts', 'contexte'],

        // ULB · Sciences Info
        ['ulb-root', 'theorie-info'],
        ['ulb-root', 'huffman'],
        ['ulb-root', 'crypto'],
        ['ulb-root', 'preuves-graphes'],
        ['theorie-info', 'huffman'],
        ['theorie-info', 'lempel-ziv'],
        ['huffman', 'lempel-ziv'],
        ['crypto', 'preuves-graphes'],
        ['preuves-graphes', 'lempel-ziv'],

        // Projets & Outils
        ['flex-lic', 'tampermonkey'],
        ['flex-lic', 'oauth-refresh'],
        ['flex-lic', 'vercel-edge'],
        ['oauth-refresh', 'playwright-cli'],
        ['tampermonkey', 'scripts-zsh'],
        ['playwright-cli', 'scripts-zsh'],
        ['vercel-edge', 'scripts-zsh'],

        // Sync & Infra
        ['github-9chrk', 'sync-vault'],
        ['github-9chrk', 'homelab-rpi5'],
        ['homelab-rpi5', 'jellyfin'],
        ['homelab-rpi5', 'vpn-local'],
        ['homelab-rpi5', 'backups'],
        ['sync-vault', 'backups'],
        ['vpn-local', 'backups'],

        // Ponts sémantiques inter-domaines (corps calleux & voies longues)
        ['projects', 'flex-lic'],
        ['projects', 'github-9chrk'],
        ['mcp-hooks', 'sync-vault'],
        ['pretooluse', 'github-9chrk'],
        ['ulb-root', 'sync-vault'],
        ['scripts-zsh', 'claude-code'],
        ['lectures', 'theorie-info'],
        ['playwright-cli', 'homelab-rpi5'],
        ['contexte', 'journal'],
        ['oauth-refresh', 'crypto'],
];

export const MOCK_CORTEX: CortexData = { domains: DOMAINS, bridges: BRIDGES, focus: "daily", demo: true };
