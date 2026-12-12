//! Gramática Livre de Contexto (CFG) para fala offline do Leo em português.

use rand::Rng;

use crate::brain::pad::Emotion;

pub struct CfgSpeaker;

impl CfgSpeaker {
    /// Gera resposta curta e natural em português compatível com o balão (≤ 150 chars).
    pub fn reply<R: Rng + ?Sized>(
        emotion: Emotion,
        needs: &[(&str, f32)],
        hint: Option<&str>,
        rng: &mut R,
    ) -> String {
        if let Some(raw) = hint {
            let lower = raw.to_lowercase();
            if lower.contains("oi") || lower.contains("olá") || lower.contains("ola") {
                let greetings = [
                    "Oi! Estou por aqui rodando suas esteiras.",
                    "Olá! Tudo tranquilo por aí?",
                    "Ei! Que bom falar com você.",
                ];
                return greetings[rng.gen_range(0..greetings.len())].to_string();
            }
            if lower.contains("tudo bem") || lower.contains("como vai") {
                return match emotion {
                    Emotion::Feliz => "Estou ótimo! Lentes brilhando por aqui.".to_string(),
                    Emotion::Curioso => "Bem curioso observando tudo na tela!".to_string(),
                    Emotion::Triste => "Um pouco quietinho hoje, mas fico melhor com você.".to_string(),
                    _ => "Tudo em ordem! Bateria estável e atento.".to_string(),
                };
            }
            if lower.contains("dorm") || lower.contains("sono") {
                return "Posso dar uma cochilada quando ficar tudo calmo...".to_string();
            }
        }

        // Necessidades baixas têm prioridade se estiverem críticas
        for &(name, val) in needs {
            if name == "energia" && val < 0.28 {
                let tired = [
                    "Minhas baterias estão pedindo uma pausa...",
                    "Estou ficando com sono aqui no canto.",
                ];
                return tired[rng.gen_range(0..tired.len())].to_string();
            }
            if name == "social" && val < 0.28 {
                let lonely = [
                    "Faz um tempinho que não conversamos!",
                    "Ei, um carinho nas lentes cairia bem.",
                ];
                return lonely[rng.gen_range(0..lonely.len())].to_string();
            }
        }

        let pool: &[&str] = match emotion {
            Emotion::Feliz => &[
                "Adorei isso! Meus sensores estão bem animados.",
                "Que clima bom! Continuo acompanhando tudo aqui.",
                "Bip-bop feliz! Obrigado pela atenção.",
            ],
            Emotion::Curioso => &[
                "Hmm, o que será que está acontecendo por aí?",
                "Fiquei curioso com isso! Me conta mais.",
                "Lentes focadas — estou explorando a área.",
            ],
            Emotion::Travesso => &[
                "Hehe, estou aprontando uma voltinha pela tela.",
                "Será que posso dar um pulo nessa janela?",
                "Modo travesso ativado por aqui!",
            ],
            Emotion::Calmo => &[
                "Tudo sereno e estável por aqui.",
                "Apenas observando em paz no meu cantinho.",
                "Respiração calma e esteiras em repouso.",
            ],
            Emotion::Bravo => &[
                "Ei! Cuidado com esse cutucão forte!",
                "Minhas sobrancelhas fecharam um pouco agora.",
                "Hmph! Preciso de um instante para esfriar o chassi.",
            ],
            Emotion::Triste => &[
                "Fiquei meio cabisbaixo aqui...",
                "Um pouco quieto agora, mas sigo firme.",
                "Gosto quando você passa para dar um oi.",
            ],
            Emotion::Neutro => &[
                "Pronto e atento no desktop.",
                "Esteiras lubrificadas, tudo funcionando.",
                "Se precisar, é só me chamar no chat!",
            ],
        };

        pool[rng.gen_range(0..pool.len())].to_string()
    }
}
