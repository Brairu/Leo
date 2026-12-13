//! Suíte completa de testes unitários e visuais do Leo (Rust nativo).

use std::path::Path;
use std::time::Instant;

use leo::avatar::{render_thought_bubble, LeoAvatar, Pose, AVATAR_HEIGHT, AVATAR_WIDTH};
use leo::brain::cfg::CfgSpeaker;
use leo::brain::goap::{GoapPlanner, WorldState};
use leo::brain::pad::{classify_pad, Emotion, PadModel, PadState};
use leo::brain::snn::{Snn, N_SENSORY};
use leo::brain::{CognitiveEngine, InteractionKind, PersonalityGenome};
use leo::perception::{categorize_activity, contains_credentials, redact_text, PrivacyGuard, REDACTED};
use leo::storage::MemoryDb;
use rand::rngs::StdRng;
use rand::SeedableRng;
use tiny_skia::{Color, Pixmap};

#[test]
fn test_snn_reprodutivel_e_rapida() {
    let mut s1 = Snn::new(42);
    let mut s2 = Snn::new(42);
    let mut inputs = [0.0_f32; N_SENSORY];
    inputs[0] = 0.9;
    inputs[1] = 0.7;

    let t0 = Instant::now();
    for _ in 0..10 {
        s1.step(&inputs, 0.016);
        s2.step(&inputs, 0.016);
    }
    let elapsed_per_step = t0.elapsed().as_secs_f64() / 10.0;

    assert_eq!(s1.weights_sh(), s2.weights_sh());
    assert_eq!(s1.emotion_activity(), s2.emotion_activity());
    assert!(elapsed_per_step < 0.01, "passo SNN muito lento: {elapsed_per_step}s");
}

#[test]
fn test_pad_sete_emocoes_e_histerese() {
    assert_eq!(classify_pad(0.8, 0.7, 0.6), Emotion::Feliz);
    assert_eq!(classify_pad(0.7, 0.3, 0.5), Emotion::Calmo);
    assert_eq!(classify_pad(0.6, 0.7, 0.7), Emotion::Travesso);
    assert_eq!(classify_pad(0.5, 0.6, 0.4), Emotion::Curioso);
    assert_eq!(classify_pad(0.2, 0.7, 0.5), Emotion::Bravo);
    assert_eq!(classify_pad(0.2, 0.3, 0.5), Emotion::Triste);
    assert_eq!(classify_pad(0.5, 0.45, 0.5), Emotion::Neutro);

    let mut pad = PadModel::new();
    pad.impulse(0.3, 0.3, 0.1);
    // Antes de 1.5s não deve trocar de rótulo
    pad.update([0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.5);
    assert_eq!(pad.snapshot().label, Emotion::Neutro);

    // Após >= 1.5s com estímulo sustentado deve trocar
    pad.update([0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 1.2);
    assert_ne!(pad.snapshot().label, Emotion::Neutro);
}

#[test]
fn test_goap_plano_e_validacao() {
    let planner = GoapPlanner::new();
    let ws = WorldState::from_needs(0.2, 0.3, 0.2, 0.8);
    assert!(planner.is_action_valid("descansar", &ws));
    assert!(!planner.is_action_valid("explorar", &ws)); // energia baixa

    let plan = planner.plan(&ws, ("cansado", false)).expect("deve encontrar plano");
    assert_eq!(plan, vec!["descansar"]);
}

#[test]
fn test_cfg_fala_pt_br_todas_emocoes() {
    let mut rng = StdRng::seed_from_u64(42);
    let needs = [("energia", 0.8), ("social", 0.7)];
    for emo in [
        Emotion::Feliz,
        Emotion::Curioso,
        Emotion::Travesso,
        Emotion::Calmo,
        Emotion::Bravo,
        Emotion::Triste,
        Emotion::Neutro,
    ] {
        let txt = CfgSpeaker::reply(emo, &needs, None, &mut rng);
        assert!(!txt.is_empty());
        assert!(txt.len() <= 150);
    }
}

#[test]
fn test_genome_mutacao_deterministica_e_cooldown() {
    let mut rng1 = StdRng::seed_from_u64(42);
    let mut rng2 = StdRng::seed_from_u64(42);
    let mut g1 = PersonalityGenome::default();
    let mut g2 = PersonalityGenome::default();

    assert!(g1.mutate(&mut rng1, 100.0, 0.15));
    assert!(g2.mutate(&mut rng2, 100.0, 0.15));
    assert_eq!(g1.curiosity, g2.curiosity);
    assert_eq!(g1.generation, 1);

    // Dentro de 60s não muta
    assert!(!g1.mutate(&mut rng1, 130.0, 0.15));
    assert_eq!(g1.generation, 1);

    // Após 60s muta
    assert!(g1.mutate(&mut rng1, 161.0, 0.15));
    assert_eq!(g1.generation, 2);
}

#[test]
fn test_privacy_25_casos_e_categorizacao() {
    let cases: &[(&str, bool)] = &[
        ("CPF 123.456.789-00", true),
        ("CPF 12345678900", true),
        ("CNPJ 12.345.678/0001-99", true),
        ("CNPJ 12345678000199", true),
        ("Cartão Luhn 4532015112830366", true),
        ("Cartão Luhn 4532 0151 1283 0366", true),
        ("Cartão Luhn 5425-2334-3010-9903", true),
        ("Não-Luhn 1234567890123456", false),
        ("JWT eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U", true),
        ("OpenAI sk-proj1234567890abcdef", true),
        ("GitHub ghp_1234567890abcdefghij123456", true),
        ("Google AIzaSyDaGmWKa4JsXZ-HjGw7ISLn_3namBG", true),
        ("AWS AKIAIOSFODNN7EXAMPLE", true),
        ("Email usuario@dominio.com.br", true),
        ("Email dev.leo+1@example.org", true),
        ("URL https://api.site.com/cb?token=secret123&x=1", true),
        ("URL https://site.com/login?password=minhasenha", true),
        ("URL https://site.com/data?apikey=abc12345", true),
        ("URL https://site.com/auth?secret=topsecret", true),
        ("URL https://site.com/oauth?access_token=tok999", true),
        ("Texto normal sem segredo", false),
        ("Editando código Rust", false),
        ("FPS 60 ativo", false),
        ("PID 42012", false),
        ("Versão 1.0.0 local", false),
    ];

    assert_eq!(cases.len(), 25);
    for &(raw, expect_redacted) in cases {
        let out = redact_text(raw);
        assert_eq!(contains_credentials(raw), expect_redacted, "falhou para: {raw}");
        if expect_redacted {
            assert!(out.contains(REDACTED), "faltou REDACTED em: {out}");
        } else {
            assert_eq!(out, raw);
        }
    }

    let guard = PrivacyGuard::default();
    assert!(guard.vision_paused);
    assert!(guard.is_blocked("chrome.exe", "Nubank - Internet Banking"));
    assert!(guard.is_blocked("1Password.exe", "Cofre"));
    assert!(!guard.is_blocked("Code.exe", "main.rs - Leo remake"));
    assert_eq!(categorize_activity("Code.exe", "main.rs"), "coding");
}

#[test]
fn test_storage_sqlite_redacao_e_genoma() {
    let db = MemoryDb::open_in_memory().expect("abre sqlite em memória");
    let g = PersonalityGenome::new(0.8, 0.3, 0.9, 0.7, 3);
    db.save_genome(&g).expect("salva genoma");
    let loaded = db.load_genome().expect("carrega genoma");
    assert_eq!(loaded.generation, 3);
    assert!((loaded.curiosity - 0.8).abs() < 0.001);

    let pad = PadState {
        pleasure: 0.7,
        arousal: 0.6,
        dominance: 0.5,
        label: Emotion::Feliz,
    };
    let rec = db
        .add_memory("episodic", "Email secreto joao@exemplo.com", pad)
        .expect("grava memória");
    assert!(!rec.summary.contains("joao@exemplo.com"));
    assert!(rec.summary.contains(REDACTED));

    let list = db.list_memories(10, Some("Email")).expect("lista memórias");
    assert_eq!(list.len(), 1);
}

#[test]
fn test_cognitive_engine_interacao_e_tick() {
    let mut engine = CognitiveEngine::default();
    let out = engine.interact(InteractionKind::Text, Some("Oi Leo, tudo bem?"));
    assert!(!out.reply.is_empty());
    assert!(out.pad.pleasure >= 0.0 && out.pad.pleasure <= 1.0);
}

#[test]
fn test_avatar_poses_locomocao_e_render_10_poses() {
    let mut av = LeoAvatar::default();
    av.step(0.016, "Feliz", "livre", 12.0, Some((300.0, 300.0)), (100.0, 100.0), false, 80.0);
    assert!(av.phase > 0.0);
    assert_eq!(av.pose, Pose::Feliz);

    av.step(0.016, "Feliz", "livre", 0.0, None, (100.0, 100.0), true, 80.0);
    assert_eq!(av.pose, Pose::Carregado);

    av.poke();
    av.step(0.016, "Neutro", "livre", 0.0, None, (100.0, 100.0), false, 20.0);

    // Renderizar imagem individual
    let mut single = Pixmap::new(AVATAR_WIDTH, AVATAR_HEIGHT).unwrap();
    av.snap_to_pose(Pose::Neutro);
    av.paint(&mut single);
    std::fs::create_dir_all("docs/screenshots").unwrap();
    single.save_png("docs/screenshots/leo_rust_normal.png").unwrap();
    assert!(Path::new("docs/screenshots/leo_rust_normal.png").exists());

    // Renderizar grade 5x2 com todas as 10 poses (igual previa_emocoes.png)
    let cols = 5u32;
    let rows = 2u32;
    let mut sheet = Pixmap::new(AVATAR_WIDTH * cols, AVATAR_HEIGHT * rows).unwrap();
    sheet.fill(Color::from_rgba8(0x1B, 0x22, 0x30, 255));

    let mut tile = Pixmap::new(AVATAR_WIDTH, AVATAR_HEIGHT).unwrap();
    for (idx, pose) in Pose::ALL.iter().enumerate() {
        av.snap_to_pose(*pose);
        av.paint(&mut tile);
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let ox = col * AVATAR_WIDTH;
        let oy = row * AVATAR_HEIGHT;

        // Compor tile sobre sheet (alfa premultiplicado)
        let sw = sheet.width() as usize;
        let sdata = sheet.data_mut();
        let tdata = tile.data();
        for y in 0..AVATAR_HEIGHT {
            for x in 0..AVATAR_WIDTH {
                let ti = ((y * AVATAR_WIDTH + x) * 4) as usize;
                let a = tdata[ti + 3] as f32 / 255.0;
                if a <= 0.0 {
                    continue;
                }
                let si = (((oy + y) * sw as u32 + (ox + x)) * 4) as usize;
                let inv = 1.0 - a;
                sdata[si] = (tdata[ti] as f32 + sdata[si] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                sdata[si + 1] = (tdata[ti + 1] as f32 + sdata[si + 1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                sdata[si + 2] = (tdata[ti + 2] as f32 + sdata[si + 2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                sdata[si + 3] = 255;
            }
        }
    }
    sheet.save_png("docs/screenshots/leo_rust_emocoes.png").unwrap();
    assert!(Path::new("docs/screenshots/leo_rust_emocoes.png").exists());

    // Balão de pensamento
    let bubble = render_thought_bubble("Oi! Esteiras lubrificadas e funcionando.");
    assert!(bubble.width() == 260 && bubble.height() > 30);
}

#[test]
fn test_snn_camadas_e_estado_dominante() {
    let mut snn = Snn::new(42);
    assert_eq!(snn.v_inputs().len(), 120);
    assert_eq!(snn.spikes_inputs().len(), 120);
    assert_eq!(snn.v_inters().len(), 250);
    assert_eq!(snn.spikes_inters().len(), 250);
    assert_eq!(snn.v_outputs().len(), 100);
    assert_eq!(snn.spikes_outputs().len(), 100);

    let inputs = [0.5_f32; N_SENSORY];
    snn.step(&inputs, 0.016);
    assert!(!snn.dominant_output_state().is_empty());
}

#[test]
fn test_manual_impulses_e_tedio() {
    use leo::brain::ManualImpulse;

    let mut engine = CognitiveEngine::default();
    let _ = engine.inject_manual_impulse(ManualImpulse::Carinho);
    let _ = engine.inject_manual_impulse(ManualImpulse::Assustar);
    let _ = engine.inject_manual_impulse(ManualImpulse::Alimentar);
    let _ = engine.inject_manual_impulse(ManualImpulse::Repreender);
    let _ = engine.inject_manual_impulse(ManualImpulse::Tedio);
    assert!(engine.is_bored(0.40));

    engine.mark_produced();
    assert!(!engine.is_bored(0.40));
}

#[test]
fn test_full_context_prompt_inclui_visao_pad_chat_genoma() {
    use leo::brain::FullCognitiveContext;

    let ctx = FullCognitiveContext {
        emotion: "Curioso".to_string(),
        pad: PadState {
            pleasure: 0.65,
            arousal: 0.60,
            dominance: 0.55,
            label: Emotion::Curioso,
        },
        snn_dominant: "Curioso".to_string(),
        energia: 0.80,
        estimulo: 0.30,
        social: 0.60,
        seguranca: 0.90,
        genome: PersonalityGenome::default(),
        mode: "active".to_string(),
        goap_goal: Some("explorar".to_string()),
        goap_action: Some("observar".to_string()),
        window_category: "coding".to_string(),
        ocr_text: "fn main() { println!(\"Leo\"); }".to_string(),
        vision_focus: "Cursor".to_string(),
        recent_chat: vec![("Você".to_string(), "Oi Leo".to_string())],
        recent_memories: vec!["Usuário programando em Rust".to_string()],
        known_facts: vec!["usuario nome Carlos".to_string()],
        home_files: vec!["diario_leo_1.md".to_string()],
    };

    let chat_prompt = ctx.build_chat_prompt("O que você está vendo?");
    assert!(chat_prompt.contains("Curioso"));
    assert!(chat_prompt.contains("fn main()"));
    assert!(chat_prompt.contains("Oi Leo"));
    assert!(chat_prompt.contains("Usuário programando em Rust"));

    let work_prompt = ctx.build_autonomous_work_prompt();
    assert!(work_prompt.contains("FILENAME:"));
    assert!(work_prompt.contains("diario_leo_1.md"));
}

#[test]
fn test_llm_scan_gguf_e_fallback() {
    use leo::brain::{generate_reply, scan_gguf_models, LlmBackendKind, LlmConfig};

    let tmp = std::env::temp_dir().join("leo_test_gguf_scan");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("modelo_b.gguf"), b"dummy").unwrap();
    std::fs::write(tmp.join("modelo_a.gguf"), b"dummy").unwrap();
    std::fs::write(tmp.join("ignorar.txt"), b"dummy").unwrap();

    let found = scan_gguf_models(&tmp);
    assert_eq!(found.len(), 2);
    assert!(found[0].ends_with("modelo_a.gguf"));

    let cfg = LlmConfig {
        backend: LlmBackendKind::OfflineCfg,
        ..Default::default()
    };
    assert!(generate_reply(&cfg, "teste").is_err());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_vision_config_e_troca_de_interesse_por_ticks() {
    use leo::perception::{compute_change_score, compute_interest_rect, VisionConfig, VisionFocusMode};

    let vcfg = VisionConfig {
        enabled: true,
        square_size: 999,
        interest_switch_ticks: 5,
        focus_mode: VisionFocusMode::AutoSwitch,
    }
    .normalized();
    assert_eq!(vcfg.square_size, 640);
    assert_eq!(vcfg.interest_switch_ticks, 10);

    let (r0, lbl0) = compute_interest_rect(
        VisionFocusMode::AutoSwitch,
        0,
        300,
        (400, 400),
        Some((100, 100, 1000, 800)),
        (0, 0, 1600, 900),
    );
    let (r1, lbl1) = compute_interest_rect(
        VisionFocusMode::AutoSwitch,
        1,
        300,
        (400, 400),
        Some((100, 100, 1000, 800)),
        (0, 0, 1600, 900),
    );
    assert_eq!(lbl0, "Cursor");
    assert_eq!(lbl1, "Centro da Janela");
    assert_ne!(r0, r1);
    assert!(r0.0 >= 0 && r0.1 >= 0);

    let img_a = vec![10u8; 64 * 4];
    let img_b = vec![200u8; 64 * 4];
    assert!(compute_change_score(&img_a, &img_a) == 0.0);
    assert!(compute_change_score(&img_a, &img_b) > 0.5);
}

#[test]
fn test_workspace_sandbox_producao_e_path_traversal() {
    use leo::autonomy::{parse_ai_artifact, sanitize_filename, write_sandboxed_file};

    assert_eq!(sanitize_filename("../../evil.exe"), "evil.md");
    assert_eq!(sanitize_filename("script_legal.py"), "script_legal.py");

    let (fname, body) = parse_ai_artifact(
        "FILENAME: notas_leo.txt\n---\nOlá mundo!",
        "fallback",
    );
    assert_eq!(fname, "notas_leo.txt");
    assert_eq!(body, "Olá mundo!");

    let tmp = std::env::temp_dir().join("leo_test_casa");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let pf = write_sandboxed_file(
        &tmp,
        "../../teste.md",
        "CPF 123.456.789-00 não pode vazar",
    )
    .expect("grava arquivo sandboxed");
    assert_eq!(pf.full_path.parent().unwrap(), tmp.canonicalize().unwrap());
    let content = std::fs::read_to_string(&pf.full_path).unwrap();
    assert!(!content.contains("123.456.789-00"));
    assert!(content.contains(REDACTED));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_logger_redige_segredos_e_filtra_categoria() {
    use leo::logging::{AppLogger, LogCategory};

    let logger = AppLogger::with_path(None);
    logger.log(LogCategory::Ia, "Token secreto sk-proj1234567890abcdef");
    logger.log(LogCategory::Visao, "Janela coding");

    let all = logger.entries(None);
    assert_eq!(all.len(), 2);
    assert!(!all[0].message.contains("sk-proj"));
    assert!(all[0].message.contains(REDACTED));

    let only_vis = logger.entries(Some(LogCategory::Visao));
    assert_eq!(only_vis.len(), 1);
    assert_eq!(only_vis[0].category, LogCategory::Visao);
}

#[test]
fn test_storage_meta_persiste_configs() {
    let db = MemoryDb::open_in_memory().unwrap();
    assert_eq!(db.get_meta("llm_config").unwrap(), None);
    db.set_meta("llm_config", r#"{"backend":"Ollama"}"#).unwrap();
    assert_eq!(
        db.get_meta("llm_config").unwrap().as_deref(),
        Some(r#"{"backend":"Ollama"}"#)
    );
}

#[cfg(windows)]
#[test]
fn test_windows_ocr_em_imagem_sintetica() {
    use leo::desktop::vision_win::run_windows_ocr;

    let pix = render_thought_bubble("LEO TESTE OCR 123");
    let res = run_windows_ocr(pix.data(), pix.width(), pix.height());
    assert!(res.is_ok(), "OCR falhou: {:?}", res.err());
}

#[test]
fn test_snn_apply_reward_modifica_pesos_e_feedback() {
    let mut engine = CognitiveEngine::default();
    let before = engine.snn.weights_sh().to_vec();
    for _ in 0..8 {
        engine.snn.inject(&[0, 1, 2, 3, 4], 1.2);
        engine.tick(0.02);
    }
    let out = engine.apply_feedback(true);
    assert!(!out.reply.is_empty());
    assert!(out.memory_summary.contains("Feedback positivo"));
    let after = engine.snn.weights_sh();
    let diff: f32 = before.iter().zip(after.iter()).map(|(a, b)| (a - b).abs()).sum();
    assert!(diff > 0.0, "apply_feedback deveria alterar pesos via elegibilidade");
}

#[test]
fn test_snn_weights_sqlite_roundtrip() {
    let db = MemoryDb::open_in_memory().unwrap();
    let mut s1 = Snn::new(42);
    for _ in 0..5 {
        s1.inject(&[0, 1, 2], 1.1);
        s1.step(&[0.4_f32; N_SENSORY], 0.02);
    }
    s1.apply_reward(1.0);
    let blob = s1.export_weights_bytes();
    db.save_snn_weights(&blob).unwrap();

    let loaded = db.load_snn_weights().unwrap().expect("pesos salvos");
    let mut s2 = Snn::new(99);
    s2.import_weights_bytes(&loaded).unwrap();
    assert_eq!(s1.weights_sh(), s2.weights_sh());
    assert_eq!(s1.weights_ho(), s2.weights_ho());
}

#[test]
fn test_facts_extraction_pt_e_persistencia_sqlite() {
    use leo::brain::extract_facts_pt;

    let frase = "Oi Leo, meu nome é Carlos, eu gosto de café, eu não gosto de bugs e meu email joao@exemplo.com";
    let facts = extract_facts_pt(frase);
    assert!(facts.iter().any(|f| f.predicate == "nome" && f.object == "Carlos" && f.polarity == 1));
    assert!(facts.iter().any(|f| f.predicate == "gosta_de" && f.object == "café" && f.polarity == 1));
    assert!(facts.iter().any(|f| f.predicate == "gosta_de" && f.object.contains("bugs") && f.polarity == -1));

    let db = MemoryDb::open_in_memory().unwrap();
    for f in &facts {
        db.upsert_fact(f).unwrap();
    }
    let stored = db.list_facts(10).unwrap();
    assert!(stored.len() >= 3);

    db.set_preference("tema", "escuro").unwrap();
    assert_eq!(db.get_preference("tema").unwrap().as_deref(), Some("escuro"));
}

#[test]
fn test_avatar_spin_scroll_e_retorno_suave() {
    let mut av = LeoAvatar::default();
    av.spin(180.0);
    av.step(0.05, "Curioso", "livre", 0.0, None, (100.0, 100.0), false, 90.0);
    assert!(av.spin_angle.abs() > 1.0, "spin deveria girar o avatar");

    for _ in 0..80 {
        av.step(0.05, "Neutro", "livre", 0.0, None, (100.0, 100.0), false, 90.0);
    }
    assert!(av.spin_angle.abs() < 0.5, "spin deveria retornar suavemente ao neutro");
}

#[test]
fn test_compute_window_perch_valido_e_limites() {
    use leo::perception::compute_window_perch;

    let wa = (0, 0, 1600, 860);
    let surface = compute_window_perch((200, 220, 900, 700), wa, 160, 180)
        .expect("janela valida deve permitir pouso");
    assert_eq!(surface.y, (220 - 180 + 22) as f32);
    assert_eq!(surface.min_x, 200.0);
    assert_eq!(surface.max_x, (900 - 160) as f32);

    // Janela muito estreita ou muito próxima ao topo da tela
    assert!(compute_window_perch((200, 220, 320, 700), wa, 160, 180).is_none());
    assert!(compute_window_perch((200, 30, 900, 700), wa, 160, 180).is_none());
}

#[test]
fn test_avatar_pulso_ritmico_musica() {
    let mut av = LeoAvatar::default();
    av.music_playing = true;
    av.step(0.05, "Neutro", "livre", 0.0, None, (100.0, 100.0), false, 90.0);
    assert!(av.bob.abs() > 0.0, "avatar deve pulsar suavemente quando musica toca");
}

#[cfg(windows)]
#[test]
fn test_media_smtc_query_nao_crasha() {
    use leo::desktop::media_win::query_media_info;

    let info = query_media_info();
    // Mesmo sem player aberto, deve retornar estrutura válida sem panic
    let _ = (info.has_session, info.is_playing, info.title, info.artist);
}

#[test]
fn test_attention_6d_som_curiosidade_e_anomalia() {
    use leo::perception::{detect_text_regions, detect_visual_anomaly, VisualAttentionTracker};

    let (w, h) = (128u32, 96u32);
    let mut rgba = vec![20u8; (w * h * 4) as usize];
    // Desenhar listras de alto contraste imitando bloco de texto entre (16..96, 16..48)
    for y in 16..48 {
        for x in 16..96 {
            let val = if (x / 2 + y / 4) % 2 == 0 { 245u8 } else { 15u8 };
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = val;
            rgba[i + 1] = val;
            rgba[i + 2] = val;
            rgba[i + 3] = 255;
        }
    }

    let regs1 = detect_text_regions(&rgba, w, h);
    assert!(!regs1.is_empty(), "deveria detectar bloco de texto SoM");
    assert_eq!(regs1[0].id, 1);

    let mut tracker = VisualAttentionTracker::default();
    let (scored1, err1) = tracker.evaluate(regs1.clone(), 0.65, "coding");
    assert!(scored1[0].score.total > 0.3);
    assert!(err1 > 0.1);

    let (scored2, _) = tracker.evaluate(regs1, 0.25, "coding");
    assert!(scored2[0].score.persistence > scored1[0].score.persistence);

    assert!(detect_visual_anomaly("Traceback (most recent call last):").is_some());
    assert!(detect_visual_anomaly("Tudo compilado com sucesso").is_none());
}

#[test]
fn test_fts5_polarmem_world_graph_e_consolidacao_sono() {
    use leo::brain::FactTriple;

    let db = MemoryDb::open_in_memory().unwrap();
    let pad = PadState {
        pleasure: 0.7,
        arousal: 0.6,
        dominance: 0.5,
        label: Emotion::Feliz,
    };

    db.add_memory("episodic", "Compilando projeto Rust com tiny-skia", pad).unwrap();
    db.add_memory("episodic", "Ajustando janela do navegador", pad).unwrap();

    let hits = db.search_memories_hybrid("Rust tiny", 5).unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].summary.contains("Rust"));

    // PolarMem: NOT_HAS deve suprimir HAS contraditório
    db.upsert_fact(&FactTriple {
        subject: "usuario".to_string(),
        predicate: "gosta_de".to_string(),
        object: "cafe".to_string(),
        confidence: 0.9,
        polarity: -1,
    })
    .unwrap();
    assert_eq!(
        db.check_fact_polarity("usuario", "gosta_de", "cafe").unwrap(),
        Some(-1)
    );
    let consistent = db.list_consistent_facts(10).unwrap();
    assert!(consistent.iter().any(|f| f.object == "cafe" && f.polarity == -1));

    // Grafo de Mundo + detecção de ciclos
    db.record_world_transition("coding", "switch", "terminal").unwrap();
    db.record_world_transition("terminal", "switch", "coding").unwrap();
    assert!(db.has_cycle_from("coding", 4).unwrap());

    // Consolidação no sono e limpeza
    let cons = db.consolidate_sleep().unwrap();
    assert!(cons.is_some());
    let purged = db.purge_old_records(1).unwrap();
    assert!(purged >= 1);
}

#[test]
fn test_effects_spring_fabrik_particulas_e_bolinha() {
    use leo::avatar::{
        render_ball_pixmap, smooth_noise_1d, solve_fabrik_2d, BallPhysics, ParticleKind,
        ParticlePool, Spring1D, BALL_SIZE,
    };

    let mut sp = Spring1D::default();
    sp.impulse(3.0);
    sp.step(0.016);
    assert!(sp.value.abs() > 0.0);

    let n = smooth_noise_1d(1.25);
    assert!((-1.0..=1.0).contains(&n));

    let chain = solve_fabrik_2d((0.0, 0.0), (12.0, -10.0), 9.0, 8.0);
    assert!((chain[0].0 - 0.0).abs() < 1e-3);
    assert!((chain[2].0 - 12.0).abs() < 1.0);

    let mut pool = ParticlePool::default();
    pool.spawn(ParticleKind::Heart, 50.0, 50.0, 0.0, -20.0, 0.8);
    assert_eq!(pool.active_count(), 1);
    pool.step(1.0);
    assert_eq!(pool.active_count(), 0);

    let mut ball = BallPhysics::new(100.0, 100.0);
    ball.step(0.03, (0, 0, 1000, 700));
    assert!(ball.check_kick(90.0, 20.0, 160.0, 180.0));
    let pix = render_ball_pixmap();
    assert_eq!(pix.width(), BALL_SIZE);
}

#[test]
fn test_rl_double_dqn_cpu_velocidade_e_aprendizado() {
    use leo::brain::{AutonomousAction, DoubleDqnAgent};

    let mut agent = DoubleDqnAgent::new(42);
    let mut rng = StdRng::seed_from_u64(42);
    let state = [0.8, 0.3, 0.6, 0.9, 0.6, 0.5, 0.2, 0.7];

    let t0 = Instant::now();
    for _ in 0..50 {
        let act = agent.select_action(&state, &mut rng);
        let r = if act == AutonomousAction::Produzir { 1.0 } else { -0.2 };
        agent.record_and_learn(state, act, r, state);
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(elapsed_ms < 100.0, "RL CPU muito lento: {elapsed_ms} ms");
    assert_eq!(agent.updates, 50);

    let q_before = agent.q_values(&state)[AutonomousAction::Produzir as usize];
    for _ in 0..25 {
        agent.record_and_learn(state, AutonomousAction::Produzir, 1.0, state);
    }
    let q_after = agent.q_values(&state)[AutonomousAction::Produzir as usize];
    assert!(q_after > q_before, "Double-DQN deveria aumentar Q(Produzir)");
}

#[test]
fn test_rede_bayesiana_disponibilidade() {
    use leo::brain::{infer_user_availability, UserStateObservation};

    let deep_focus = infer_user_availability(&UserStateObservation {
        coding_or_writing: true,
        entertainment: false,
        idle_secs: 1.0,
        window_switches_per_min: 1.0,
        recent_ocr_errors: 0,
        music_playing: true,
    });
    assert!(deep_focus.p_focused > deep_focus.p_available);
    assert!(!deep_focus.should_speak_spontaneously());

    let sum = deep_focus.p_focused + deep_focus.p_frustrated + deep_focus.p_available;
    assert!((sum - 1.0).abs() < 1e-4);

    let frustrated = infer_user_availability(&UserStateObservation {
        coding_or_writing: true,
        entertainment: false,
        idle_secs: 2.0,
        window_switches_per_min: 12.0,
        recent_ocr_errors: 3,
        music_playing: false,
    });
    assert!(frustrated.p_frustrated > deep_focus.p_frustrated);
}

#[test]
fn test_assistant_seguro_validacao_resumo_e_organizacao() {
    use leo::autonomy::{execute_confirmed, validate_and_describe, AssistantProposal};

    let bad = AssistantProposal::OpenApp {
        app_id: "cmd".to_string(),
    };
    assert!(validate_and_describe(&bad).is_err());

    let good_app = AssistantProposal::OpenApp {
        app_id: "notepad".to_string(),
    };
    assert_eq!(execute_confirmed(&good_app).unwrap(), "EXEC:notepad.exe");

    let tmp = std::env::temp_dir().join("leo_test_assistant");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let nota = tmp.join("anotacao.md");
    std::fs::write(&nota, "Linha 1\nEmail secreto joao@exemplo.com\n").unwrap();

    let sum = execute_confirmed(&AssistantProposal::SummarizeFile { path: nota }).unwrap();
    assert!(sum.contains("2 linhas"));
    assert!(!sum.contains("joao@exemplo.com"));

    let org = execute_confirmed(&AssistantProposal::OrganizeFolder { dir: tmp.clone() }).unwrap();
    assert!(org.contains("1 arquivo(s)"));
    assert!(tmp.join("Documentos").join("anotacao.md").is_file());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_avatar_glance_sem_sweep_nao_forca_foco() {
    use leo::avatar::AVATAR_FOOT_PADDING;

    assert_eq!(AVATAR_FOOT_PADDING, 18);

    let mut av = LeoAvatar::default();
    av.glance_at(400.0, 200.0, 1.2, false);
    av.step(0.05, "Neutro", "livre", 0.0, None, (100.0, 100.0), false, 90.0);
    assert_eq!(av.pose, Pose::Neutro);

    av.glance_at(400.0, 200.0, 1.2, true);
    av.step(0.05, "Neutro", "livre", 0.0, None, (100.0, 100.0), false, 90.0);
    assert_eq!(av.pose, Pose::Foco);
}
