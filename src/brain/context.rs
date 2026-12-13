//! Contexto cognitivo completo para prompts da IA local (visão/OCR, PAD, necessidades, genoma, chat, memórias e Casa).

use crate::brain::genome::PersonalityGenome;
use crate::brain::pad::PadState;

#[derive(Debug, Clone)]
pub struct FullCognitiveContext {
    pub emotion: String,
    pub pad: PadState,
    pub snn_dominant: String,
    pub energia: f32,
    pub estimulo: f32,
    pub social: f32,
    pub seguranca: f32,
    pub genome: PersonalityGenome,
    pub mode: String,
    pub goap_goal: Option<String>,
    pub goap_action: Option<String>,
    pub window_category: String,
    pub ocr_text: String,
    pub vision_focus: String,
    pub recent_chat: Vec<(String, String)>,
    pub recent_memories: Vec<String>,
    pub known_facts: Vec<String>,
    pub home_files: Vec<String>,
}

impl FullCognitiveContext {
    /// Formata bloco completo de estado interno + percepção para o modelo de linguagem.
    pub fn format_state_block(&self) -> String {
        let ocr_snippet = if self.ocr_text.trim().is_empty() {
            "[nenhum texto capturado ou visão pausada]".to_string()
        } else {
            self.ocr_text.chars().take(600).collect()
        };

        let chat_block = if self.recent_chat.is_empty() {
            "  (sem mensagens recentes)".to_string()
        } else {
            self.recent_chat
                .iter()
                .rev()
                .take(6)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(|(s, t)| format!("  - {s}: {t}"))
                .collect::<Vec<_>>()
                .join("\n")
        };

        let mem_block = if self.recent_memories.is_empty() {
            "  (nenhuma memória)".to_string()
        } else {
            self.recent_memories
                .iter()
                .take(5)
                .map(|m| format!("  - {m}"))
                .collect::<Vec<_>>()
                .join("\n")
        };

        let facts_block = if self.known_facts.is_empty() {
            "  (nenhum fato aprendido ainda)".to_string()
        } else {
            self.known_facts
                .iter()
                .take(8)
                .map(|f| format!("  - {f}"))
                .collect::<Vec<_>>()
                .join("\n")
        };

        let home_block = if self.home_files.is_empty() {
            "nenhum".to_string()
        } else {
            self.home_files
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        };

        format!(
            "Você é o Leo, um pequeno robô de esteiras curioso que vive no desktop Windows do usuário.\n\
Responda sempre em português do Brasil, com personalidade própria e concisão.\n\n\
[ESTADO INTERNO]\n\
- Emoção PAD: {} (SNN dominante: {}) | P={:.2} A={:.2} D={:.2}\n\
- Necessidades: Energia={:.0}% | Estímulo={:.0}% | Social={:.0}% | Segurança={:.0}%\n\
- Genoma (geração {}): Curiosidade={:.2}, Travessura={:.2}, Empatia={:.2}, Resiliência={:.2}\n\
- Modo: {} | Objetivo GOAP: {} | Ação GOAP: {}\n\n\
[VISÃO & AMBIENTE]\n\
- Categoria da janela ativa: {} | Foco visual: {}\n\
- Texto visto pelo OCR agora:\n{}\n\n\
[MEMÓRIAS RECENTES]\n{}\n\n\
[FATOS SEMÂNTICOS CONHECIDOS]\n{}\n\n\
[HISTÓRICO DE CHAT]\n{}\n\n\
[ARQUIVOS NA CASA]\n{}\n",
            self.emotion,
            self.snn_dominant,
            self.pad.pleasure,
            self.pad.arousal,
            self.pad.dominance,
            self.energia * 100.0,
            self.estimulo * 100.0,
            self.social * 100.0,
            self.seguranca * 100.0,
            self.genome.generation,
            self.genome.curiosity,
            self.genome.mischief,
            self.genome.empathy,
            self.genome.resilience,
            self.mode,
            self.goap_goal.as_deref().unwrap_or("nenhum"),
            self.goap_action.as_deref().unwrap_or("livre"),
            self.window_category,
            self.vision_focus,
            ocr_snippet,
            mem_block,
            facts_block,
            chat_block,
            home_block,
        )
    }

    /// Constrói prompt completo para responder ao usuário no chat.
    pub fn build_chat_prompt(&self, user_message: &str) -> String {
        format!(
            "{}\n[MENSAGEM ATUAL DO USUÁRIO]\n{}\n\n\
Responda diretamente em até 3 frases naturais em português (sem tags ou JSON):",
            self.format_state_block(),
            user_message.trim()
        )
    }

    /// Constrói prompt para o Leo criar um arquivo sozinho na sua pasta Casa quando entediado.
    pub fn build_autonomous_work_prompt(&self) -> String {
        format!(
            "{}\n[TAREFA AUTÔNOMA NA CASA]\n\
Você está entediado no desktop e resolveu criar um arquivo útil, criativo ou reflexivo na sua pasta Casa (.txt, .md ou .py).\n\
Considere seu humor PAD, o que você viu na tela (se houver) e suas memórias.\n\
Responda EXATAMENTE neste formato:\n\
FILENAME: nome_curto.md\n\
---\n\
<conteúdo completo do arquivo aqui>",
            self.format_state_block()
        )
    }
}
