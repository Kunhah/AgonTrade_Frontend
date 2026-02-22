use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;
use crate::seo::{apply_seo, privacy_seo};

struct PolicySection {
    title: &'static str,
    bullets: Vec<&'static str>,
}

struct PolicyCopy {
    title: &'static str,
    subtitle: &'static str,
    last_updated: &'static str,
    ai_notice: &'static str,
    sections: Vec<PolicySection>,
}

fn privacy_copy(lang: Language) -> PolicyCopy {
    match lang {
        Language::PtBr => PolicyCopy {
            title: "Política de Privacidade",
            subtitle: "Esta política explica como a EpochalQuant coleta, usa, compartilha e protege seus dados ao utilizar nossos serviços.",
            last_updated: "Última atualização: 27 de janeiro de 2026",
            ai_notice: "Aviso importante: este texto foi gerado com auxílio de IA como rascunho inicial e será revisado e atualizado periodicamente pela equipe da EpochalQuant.",
            sections: vec![
                PolicySection {
                    title: "Resumo",
                    bullets: vec![
                        "Coletamos apenas o necessário para operar a plataforma, melhorar a experiência e cumprir obrigações legais.",
                        "Você controla preferências de marketing e pode solicitar acesso, correção ou exclusão quando aplicável.",
                        "Não vendemos dados pessoais. Compartilhamos apenas com provedores essenciais ou quando exigido por lei.",
                        "Aplicamos medidas de segurança técnicas e organizacionais para proteger suas informações.",
                    ],
                },
                PolicySection {
                    title: "Dados que coletamos",
                    bullets: vec![
                        "Cadastro: nome, e-mail, país, idioma, senha e verificações de segurança.",
                        "Uso: páginas visitadas, cliques, preferências, eventos e histórico de configuração de bots.",
                        "Técnicos: IP, navegador, dispositivo, sistema operacional, logs e diagnósticos.",
                        "Pagamentos: dados mínimos para cobrança e prevenção a fraudes (geridos por provedores de pagamento).",
                        "Suporte: mensagens, anexos e registros de atendimento quando você entra em contato.",
                    ],
                },
                PolicySection {
                    title: "Fontes de dados",
                    bullets: vec![
                        "Informações fornecidas diretamente por você ao criar conta ou atualizar perfil.",
                        "Dados coletados automaticamente por cookies, logs e ferramentas de analytics.",
                        "Dados de provedores terceirizados, como processadores de pagamento e serviços antifraude.",
                    ],
                },
                PolicySection {
                    title: "Como usamos seus dados",
                    bullets: vec![
                        "Autenticação, gestão de conta e prestação do serviço.",
                        "Operação de bots, dashboards, alertas e personalização da experiência.",
                        "Segurança, prevenção a fraudes, auditoria e integridade da plataforma.",
                        "Comunicações operacionais (ex.: avisos de segurança, mudanças de produto).",
                        "Marketing e conteúdos somente com seu consentimento, quando exigido.",
                        "Cumprimento de obrigações legais, fiscais e regulatórias aplicáveis.",
                    ],
                },
                PolicySection {
                    title: "Base legal e consentimento",
                    bullets: vec![
                        "Processamos dados para executar o contrato e fornecer o serviço.",
                        "Quando necessário, solicitamos consentimento para comunicações de marketing.",
                        "Podemos tratar dados para cumprir obrigações legais ou proteger direitos.",
                    ],
                },
                PolicySection {
                    title: "Compartilhamento de dados",
                    bullets: vec![
                        "Provedores essenciais: hospedagem, analytics, e-mail, pagamentos e suporte.",
                        "Autoridades legais quando exigido por lei ou por ordem válida.",
                        "Transações corporativas (ex.: fusão ou aquisição), com aviso quando aplicável.",
                        "Nunca compartilhamos dados para publicidade de terceiros sem permissão.",
                    ],
                },
                PolicySection {
                    title: "Cookies e tecnologias similares",
                    bullets: vec![
                        "Usamos cookies para autenticação, preferências e métricas de uso.",
                        "Você pode bloquear cookies no navegador, mas recursos essenciais podem falhar.",
                        "Ferramentas de analytics podem coletar dados agregados para melhoria do produto.",
                    ],
                },
                PolicySection {
                    title: "Dados sensíveis e menores",
                    bullets: vec![
                        "Não solicitamos dados sensíveis. Se enviados, tratamos com cautela.",
                        "A plataforma não é destinada a menores de idade sem autorização legal.",
                    ],
                },
                PolicySection {
                    title: "Transferências internacionais",
                    bullets: vec![
                        "Seus dados podem ser processados em países diferentes do seu.",
                        "Adotamos salvaguardas contratuais e técnicas para proteger transferências.",
                    ],
                },
                PolicySection {
                    title: "Segurança",
                    bullets: vec![
                        "Criptografia em trânsito e controles de acesso com privilégios mínimos.",
                        "Monitoramento, logs e medidas antiabuso para proteger a plataforma.",
                        "Nenhum sistema é 100% seguro; encorajamos boas práticas de senha.",
                    ],
                },
                PolicySection {
                    title: "Retenção",
                    bullets: vec![
                        "Mantemos dados pelo tempo necessário para o serviço e obrigações legais.",
                        "Após o término, podemos reter registros mínimos para auditoria e segurança.",
                    ],
                },
                PolicySection {
                    title: "Seus direitos",
                    bullets: vec![
                        "Solicitar acesso, correção, portabilidade ou exclusão quando aplicável.",
                        "Revogar consentimento de marketing a qualquer momento.",
                        "Solicitar informações sobre compartilhamentos e retenção.",
                    ],
                },
                PolicySection {
                    title: "Links e serviços de terceiros",
                    bullets: vec![
                        "Podemos oferecer integrações de terceiros. Cada uma possui sua própria política.",
                        "Não somos responsáveis por práticas de privacidade de terceiros.",
                    ],
                },
                PolicySection {
                    title: "Atualizações desta política",
                    bullets: vec![
                        "Podemos atualizar esta política periodicamente.",
                        "Avisaremos sobre mudanças relevantes por meio do site ou e-mail.",
                    ],
                },
                PolicySection {
                    title: "Contato",
                    bullets: vec![
                        "Para dúvidas ou solicitações, utilize os canais de suporte oficiais disponíveis no site.",
                    ],
                },
            ],
        },
        Language::Es => PolicyCopy {
            title: "Política de Privacidad",
            subtitle: "Esta política explica cómo EpochalQuant recopila, usa, comparte y protege tus datos al usar nuestros servicios.",
            last_updated: "Última actualización: 27 de enero de 2026",
            ai_notice: "Aviso importante: este texto fue generado con ayuda de IA como borrador inicial y será revisado y actualizado periódicamente por el equipo de EpochalQuant.",
            sections: vec![
                PolicySection {
                    title: "Resumen",
                    bullets: vec![
                        "Recopilamos solo lo necesario para operar la plataforma, mejorar la experiencia y cumplir obligaciones legales.",
                        "Controlas preferencias de marketing y puedes solicitar acceso, corrección o eliminación cuando aplique.",
                        "No vendemos datos personales. Compartimos solo con proveedores esenciales o por obligación legal.",
                        "Aplicamos medidas de seguridad técnicas y organizativas para proteger tus datos.",
                    ],
                },
                PolicySection {
                    title: "Datos que recopilamos",
                    bullets: vec![
                        "Registro: nombre, correo, país, idioma, contraseña y verificaciones de seguridad.",
                        "Uso: páginas visitadas, clics, preferencias, eventos e historial de bots.",
                        "Técnicos: IP, navegador, dispositivo, sistema operativo, logs y diagnósticos.",
                        "Pagos: datos mínimos para facturación y prevención de fraude (gestionados por proveedores).",
                        "Soporte: mensajes, adjuntos y registros de atención cuando contactas al soporte.",
                    ],
                },
                PolicySection {
                    title: "Fuentes de datos",
                    bullets: vec![
                        "Información proporcionada por ti al crear cuenta o actualizar perfil.",
                        "Datos recopilados automáticamente por cookies, logs y analítica.",
                        "Datos de terceros, como procesadores de pago y servicios antifraude.",
                    ],
                },
                PolicySection {
                    title: "Cómo usamos tus datos",
                    bullets: vec![
                        "Autenticación, gestión de cuenta y prestación del servicio.",
                        "Operación de bots, paneles, alertas y personalización.",
                        "Seguridad, prevención de fraude, auditoría e integridad de la plataforma.",
                        "Comunicaciones operativas (avisos de seguridad o cambios de producto).",
                        "Marketing y contenidos solo con tu consentimiento cuando se requiera.",
                        "Cumplimiento de obligaciones legales, fiscales y regulatorias.",
                    ],
                },
                PolicySection {
                    title: "Base legal y consentimiento",
                    bullets: vec![
                        "Tratamos datos para ejecutar el contrato y brindar el servicio.",
                        "Cuando sea necesario, solicitamos consentimiento para marketing.",
                        "Podemos tratar datos para cumplir obligaciones legales o proteger derechos.",
                    ],
                },
                PolicySection {
                    title: "Compartición de datos",
                    bullets: vec![
                        "Proveedores esenciales: hosting, analítica, correo, pagos y soporte.",
                        "Autoridades legales cuando la ley lo exige o por orden válida.",
                        "Transacciones corporativas (fusiones o adquisiciones), con aviso cuando aplique.",
                        "No compartimos datos para publicidad de terceros sin permiso.",
                    ],
                },
                PolicySection {
                    title: "Cookies y tecnologías similares",
                    bullets: vec![
                        "Usamos cookies para autenticación, preferencias y métricas de uso.",
                        "Puedes bloquear cookies en tu navegador, pero funciones esenciales pueden fallar.",
                        "Herramientas de analítica pueden recopilar datos agregados para mejorar el producto.",
                    ],
                },
                PolicySection {
                    title: "Datos sensibles y menores",
                    bullets: vec![
                        "No solicitamos datos sensibles. Si se envían, los tratamos con cuidado.",
                        "La plataforma no está dirigida a menores sin autorización legal.",
                    ],
                },
                PolicySection {
                    title: "Transferencias internacionales",
                    bullets: vec![
                        "Tus datos pueden procesarse en países distintos al tuyo.",
                        "Adoptamos salvaguardas contractuales y técnicas para estas transferencias.",
                    ],
                },
                PolicySection {
                    title: "Seguridad",
                    bullets: vec![
                        "Cifrado en tránsito y controles de acceso con privilegios mínimos.",
                        "Monitoreo, logs y medidas antiabuso para proteger la plataforma.",
                        "Ningún sistema es 100% seguro; recomendamos buenas prácticas de contraseña.",
                    ],
                },
                PolicySection {
                    title: "Retención",
                    bullets: vec![
                        "Conservamos datos el tiempo necesario para el servicio y obligaciones legales.",
                        "Tras el cierre, podemos conservar registros mínimos para auditoría y seguridad.",
                    ],
                },
                PolicySection {
                    title: "Tus derechos",
                    bullets: vec![
                        "Solicitar acceso, corrección, portabilidad o eliminación cuando aplique.",
                        "Revocar consentimiento de marketing en cualquier momento.",
                        "Solicitar información sobre compartición y retención.",
                    ],
                },
                PolicySection {
                    title: "Enlaces y servicios de terceros",
                    bullets: vec![
                        "Podemos ofrecer integraciones de terceros con sus propias políticas.",
                        "No somos responsables de prácticas de privacidad de terceros.",
                    ],
                },
                PolicySection {
                    title: "Actualizaciones de esta política",
                    bullets: vec![
                        "Podemos actualizar esta política periódicamente.",
                        "Avisaremos cambios relevantes por el sitio o correo.",
                    ],
                },
                PolicySection {
                    title: "Contacto",
                    bullets: vec![
                        "Para dudas o solicitudes, usa los canales de soporte oficiales del sitio.",
                    ],
                },
            ],
        },
        Language::EnUs => PolicyCopy {
            title: "Privacy Policy",
            subtitle: "This policy explains how EpochalQuant collects, uses, shares, and protects your data when you use our services.",
            last_updated: "Last updated: January 27, 2026",
            ai_notice: "Important notice: this text is an AI-assisted initial draft and will be reviewed and updated periodically by the EpochalQuant team.",
            sections: vec![
                PolicySection {
                    title: "Summary",
                    bullets: vec![
                        "We collect only what is needed to run the platform, improve the experience, and meet legal obligations.",
                        "You control marketing preferences and can request access, correction, or deletion where applicable.",
                        "We do not sell personal data. We only share with essential providers or as required by law.",
                        "We apply technical and organizational safeguards to protect your information.",
                    ],
                },
                PolicySection {
                    title: "Data we collect",
                    bullets: vec![
                        "Registration data: name, email, country, language, password, and security checks.",
                        "Usage data: pages visited, clicks, preferences, events, and bot configuration history.",
                        "Technical data: IP address, browser, device, operating system, logs, and diagnostics.",
                        "Payment data: minimal data needed for billing and fraud prevention (handled by processors).",
                        "Support data: messages, attachments, and support tickets when you contact us.",
                    ],
                },
                PolicySection {
                    title: "Data sources",
                    bullets: vec![
                        "Information you provide directly when creating an account or updating a profile.",
                        "Automatically collected data via cookies, logs, and analytics tools.",
                        "Third-party data from payment processors and anti-fraud services.",
                    ],
                },
                PolicySection {
                    title: "How we use your data",
                    bullets: vec![
                        "Authentication, account management, and service delivery.",
                        "Bot operations, dashboards, alerts, and personalization.",
                        "Security, fraud prevention, auditing, and platform integrity.",
                        "Operational communications (security notices or product changes).",
                        "Marketing and content only with your consent where required.",
                        "Compliance with applicable legal, tax, and regulatory obligations.",
                    ],
                },
                PolicySection {
                    title: "Legal bases and consent",
                    bullets: vec![
                        "We process data to perform the contract and provide the service.",
                        "Where required, we ask for consent for marketing communications.",
                        "We may process data to comply with legal obligations or protect rights.",
                    ],
                },
                PolicySection {
                    title: "Data sharing",
                    bullets: vec![
                        "Essential providers: hosting, analytics, email, payments, and support.",
                        "Legal authorities when required by law or a valid order.",
                        "Corporate transactions (mergers or acquisitions), with notice where applicable.",
                        "We do not share data for third-party advertising without permission.",
                    ],
                },
                PolicySection {
                    title: "Cookies and similar technologies",
                    bullets: vec![
                        "We use cookies for authentication, preferences, and usage metrics.",
                        "You can block cookies in your browser, but core features may break.",
                        "Analytics tools may collect aggregated data to improve the product.",
                    ],
                },
                PolicySection {
                    title: "Sensitive data and minors",
                    bullets: vec![
                        "We do not request sensitive data. If submitted, we handle it with care.",
                        "The platform is not intended for minors without legal authorization.",
                    ],
                },
                PolicySection {
                    title: "International transfers",
                    bullets: vec![
                        "Your data may be processed in countries different from yours.",
                        "We apply contractual and technical safeguards for these transfers.",
                    ],
                },
                PolicySection {
                    title: "Security",
                    bullets: vec![
                        "Encryption in transit and access controls with least privilege.",
                        "Monitoring, logging, and anti-abuse measures to protect the platform.",
                        "No system is 100% secure; we encourage strong password hygiene.",
                    ],
                },
                PolicySection {
                    title: "Retention",
                    bullets: vec![
                        "We retain data as long as needed for service delivery and legal obligations.",
                        "After termination, we may keep minimal records for audits and security.",
                    ],
                },
                PolicySection {
                    title: "Your rights",
                    bullets: vec![
                        "Request access, correction, portability, or deletion where applicable.",
                        "Withdraw marketing consent at any time.",
                        "Request information about sharing and retention.",
                    ],
                },
                PolicySection {
                    title: "Links and third-party services",
                    bullets: vec![
                        "We may offer third-party integrations with their own policies.",
                        "We are not responsible for third-party privacy practices.",
                    ],
                },
                PolicySection {
                    title: "Updates to this policy",
                    bullets: vec![
                        "We may update this policy from time to time.",
                        "Material changes will be communicated on the site or by email.",
                    ],
                },
                PolicySection {
                    title: "Contact",
                    bullets: vec![
                        "For questions or requests, use the official support channels listed on the site.",
                    ],
                },
            ],
        },
    }
}

#[component]
pub fn PrivacyPage(lang: Language) -> Element {
    let language = lang;
    let copy = privacy_copy(language);
    let seo_content = privacy_seo(language);

    use_effect(move || {
        apply_seo(&seo_content);
    });

    rsx! {
        section { class: "gradient-bg legal-page",
            div { class: "legal-bg-orb legal-bg-orb-left" }
            div { class: "legal-bg-orb legal-bg-orb-right" }
            div { class: "container legal-shell",
                header { class: "legal-hero",
                    span { class: "legal-badge",
                        i { class: "fa fa-shield" }
                        "Legal"
                    }
                    h1 { class: "legal-title", "{copy.title}" }
                    p { class: "legal-subtitle", "{copy.subtitle}" }
                    div { class: "legal-meta-grid",
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", "Updated" }
                            p { class: "legal-meta-value", "{copy.last_updated}" }
                        }
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", "Coverage" }
                            p { class: "legal-meta-value", "{copy.sections.len()} sections" }
                        }
                        div { class: "legal-meta-card",
                            p { class: "legal-meta-label", "Related" }
                            Link { class: "legal-meta-link", to: Route::TermsRoute { lang: language }, "Terms of Service" }
                        }
                    }
                    div { class: "legal-notice legal-notice-warning", "{copy.ai_notice}" }
                }

                div { class: "legal-content-grid",
                    aside { class: "glass-card legal-sidebar",
                        h2 { class: "legal-sidebar-title", "On this page" }
                        ul { class: "legal-toc-list",
                            for (index, section) in copy.sections.iter().enumerate() {
                                li {
                                    span { class: "legal-toc-index", "{index + 1}" }
                                    span { "{section.title}" }
                                }
                            }
                        }
                    }

                    div { class: "legal-sections",
                        for (index, section) in copy.sections.iter().enumerate() {
                            article { class: "glass-card legal-section-card",
                                div { class: "legal-section-title-row",
                                    span { class: "legal-section-index", "{index + 1}" }
                                    h3 { class: "legal-section-title", "{section.title}" }
                                }
                                ul { class: "legal-section-list",
                                    for bullet in section.bullets.iter() {
                                        li { "{bullet}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
