//! The language a readme is written in, detected from each language pack's install vocabulary and reported as an insight.

use super::{PackageReport, ReadmeInsight, normalize_readme_line, build_readme_insight, ReadmeInsightKind, ReadmeInsightText, ReadmeInsightMeta};

pub(in crate::planning::analysis) const LANGUAGE_PACK_MIN_HITS: usize = 2;

pub(in crate::planning::analysis) const LANGUAGE_PACK_BASE_CONFIDENCE: f32 = 0.62;

pub(in crate::planning::analysis) const LANGUAGE_PACK_HIT_CONFIDENCE: f32 = 0.06;

pub(in crate::planning::analysis) const LANGUAGE_PACK_MAX_CONFIDENCE: f32 = 0.86;

pub(in crate::planning::analysis) fn add_language_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for document in &report.readme_documents
    {
        let normalized = normalize_readme_line(&document.text);
        for (language, confidence) in detected_language_packs(&normalized)
        {
            let insight = readme_insight!(
                ReadmeInsightKind::Language,
                format!("{language} keyword pack"),
                format!(
                    "detected {language} install keywords; deterministic multilingual rules were applied"
                ),
                ReadmeInsightMeta {
                    source_readme: &document.path,
                    line_number: 0,
                    evidence: "",
                    confidence,
                    rule_id: &format!("language.{language}"),
                },
            );
            insights.push(insight);
        }
    }
}

pub(in crate::planning::analysis) fn detected_language_packs(text: &str) -> Vec<(&'static str, f32)>
{
    let packs = [
        (
            "spanish",
            [
                "copiar",
                "copia",
                "carpeta del juego",
                "directorio del juego",
                "instalar",
            ],
        ),
        (
            "portuguese",
            [
                "copie",
                "copiar",
                "pasta do jogo",
                "diretorio do jogo",
                "instalar",
            ],
        ),
        (
            "polish",
            [
                "skopiuj",
                "folderu gry",
                "katalogu gry",
                "instalacja",
                "wymaga",
            ],
        ),
        (
            "russian-translit",
            [
                "skopiruyte",
                "papku s igroy",
                "papka igry",
                "ustanovka",
                "trebuetsya",
            ],
        ),
    ];
    return packs
        .iter()
        .filter_map(|(language, words)| {
            let hits = words.iter().filter(|word| text.contains(**word)).count();
            if hits >= LANGUAGE_PACK_MIN_HITS
            {
                Some((
                    *language,
                    (LANGUAGE_PACK_BASE_CONFIDENCE + (hits as f32 * LANGUAGE_PACK_HIT_CONFIDENCE))
                        .min(LANGUAGE_PACK_MAX_CONFIDENCE),
                ))
            }
            else
            {
                None
            }
        })
        .collect();
}
