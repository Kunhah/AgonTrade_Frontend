use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;
use crate::seo::{apply_seo, terms_seo};

struct TermsSection {
    title: &'static str,
    bullets: Vec<&'static str>,
}

struct TermsCopy {
    title: &'static str,
    subtitle: &'static str,
    last_updated: &'static str,
    ai_notice: &'static str,
    sections: Vec<TermsSection>,
}

fn terms_copy(lang: Language) -> TermsCopy {
    match lang {
        Language::PtBr => TermsCopy {
            title: "Termos de Serviço",
            subtitle: "Estes termos regulam o uso da plataforma EpochalQuant e serviços relacionados.",
            last_updated: "Última atualização: 22 de fevereiro de 2026",
            ai_notice: "Este texto é revisado periodicamente pela equipe da EpochalQuant e pode ser atualizado quando recursos, processos ou requisitos legais mudarem.",
            sections: vec![
                TermsSection {
                    title: "Aceitação dos termos",
                    bullets: vec![
                        "Ao acessar ou usar a plataforma, você concorda com estes termos.",
                        "Se não concordar, não utilize os serviços.",
                        "Podemos fornecer versões adicionais de termos para recursos específicos.",
                    ],
                },
                TermsSection {
                    title: "Elegibilidade e contas",
                    bullets: vec![
                        "Você deve ter capacidade legal para firmar este acordo.",
                        "É responsável por manter a confidencialidade de suas credenciais.",
                        "Você deve fornecer informações verdadeiras e atualizadas.",
                        "Podemos solicitar verificações adicionais por motivos de segurança.",
                    ],
                },
                TermsSection {
                    title: "Uso permitido",
                    bullets: vec![
                        "Utilize a plataforma apenas para fins legítimos e em conformidade com a lei.",
                        "Não tente burlar segurança, automatizar acessos não autorizados ou explorar falhas.",
                        "É proibido interferir na disponibilidade, integridade ou desempenho do serviço.",
                    ],
                },
                TermsSection {
                    title: "Conteúdo e dados",
                    bullets: vec![
                        "Você mantém a titularidade dos dados inseridos na plataforma.",
                        "Concede licença para processarmos os dados a fim de operar os serviços.",
                        "Podemos gerar métricas agregadas e anonimizadas para melhoria do produto.",
                    ],
                },
                TermsSection {
                    title: "Riscos de trading",
                    bullets: vec![
                        "Trading de criptoativos envolve risco significativo e pode resultar em perdas.",
                        "A EpochalQuant não garante resultados financeiros ou performance futura.",
                        "Você é o único responsável por decisões de investimento e configuração de bots.",
                        "Nada aqui constitui aconselhamento financeiro, jurídico ou tributário.",
                    ],
                },
                TermsSection {
                    title: "Assinaturas e pagamentos",
                    bullets: vec![
                        "Planos pagos são cobrados conforme a periodicidade escolhida.",
                        "Impostos e tarifas podem ser aplicáveis de acordo com sua jurisdição.",
                        "Cancelamentos interrompem renovações futuras, sem reembolso proporcional salvo exigência legal.",
                        "Podemos alterar preços com aviso prévio razoável.",
                    ],
                },
                TermsSection {
                    title: "Serviços de terceiros",
                    bullets: vec![
                        "Integrações de terceiros podem estar sujeitas a termos próprios.",
                        "Não nos responsabilizamos por falhas, dados ou serviços de terceiros.",
                    ],
                },
                TermsSection {
                    title: "Marketplace e licenças de estratégia",
                    bullets: vec![
                        "Ao publicar uma estratégia, você declara que tem direitos para compartilhar a configuração e o conteúdo enviado.",
                        "Salvar uma estratégia no marketplace concede apenas uma licença limitada, pessoal e revogável para uso interno na plataforma.",
                        "É proibido revender, redistribuir ou republicar estratégias de terceiros sem autorização.",
                        "Podemos remover conteúdo, limitar acesso e atender denúncias de infração, fraude, abuso ou violação de direitos.",
                    ],
                },
                TermsSection {
                    title: "Afiliados e promoções",
                    bullets: vec![
                        "Participantes de programas de indicação ou afiliação devem divulgar claramente quando receberem comissão ou outro benefício.",
                        "É proibido fazer promessas enganosas, garantias de retorno ou declarações não comprovadas em campanhas e publicações.",
                    ],
                },
                TermsSection {
                    title: "Disponibilidade e mudanças",
                    bullets: vec![
                        "Podemos modificar, suspender ou descontinuar recursos para melhorar o serviço.",
                        "Não garantimos disponibilidade contínua ou livre de interrupções.",
                    ],
                },
                TermsSection {
                    title: "Propriedade intelectual",
                    bullets: vec![
                        "A plataforma, marcas e conteúdos pertencem à EpochalQuant ou licenciantes.",
                        "Você não pode copiar, modificar ou redistribuir sem autorização.",
                    ],
                },
                TermsSection {
                    title: "Suspensão e encerramento",
                    bullets: vec![
                        "Podemos suspender ou encerrar contas que violem estes termos ou apresentem risco.",
                        "Você pode encerrar sua conta conforme disponível nas configurações.",
                        "Após encerramento, alguns dados podem ser retidos por motivos legais.",
                    ],
                },
                TermsSection {
                    title: "Limitação de responsabilidade",
                    bullets: vec![
                        "Na medida permitida por lei, não somos responsáveis por perdas indiretas ou lucros cessantes.",
                        "Não garantimos precisão de dados de terceiros ou ausência de interrupções.",
                        "Nossa responsabilidade total é limitada conforme permitido por lei aplicável.",
                    ],
                },
                TermsSection {
                    title: "Indenização",
                    bullets: vec![
                        "Você concorda em indenizar a EpochalQuant por violações destes termos ou uso indevido.",
                    ],
                },
                TermsSection {
                    title: "Alterações nos termos",
                    bullets: vec![
                        "Podemos atualizar estes termos periodicamente.",
                        "Mudanças relevantes serão comunicadas no site ou por e-mail.",
                    ],
                },
                TermsSection {
                    title: "Contato",
                    bullets: vec![
                        "Para dúvidas sobre estes termos, utilize os canais oficiais disponíveis no site.",
                    ],
                },
            ],
        },
        Language::Es => TermsCopy {
            title: "Términos de Servicio",
            subtitle: "Estos términos regulan el uso de la plataforma EpochalQuant y servicios relacionados.",
            last_updated: "Última actualización: 22 de febrero de 2026",
            ai_notice: "Este texto es revisado periódicamente por el equipo de EpochalQuant y puede actualizarse cuando cambien funciones, procesos o requisitos legales.",
            sections: vec![
                TermsSection {
                    title: "Aceptación de los términos",
                    bullets: vec![
                        "Al acceder o usar la plataforma, aceptas estos términos.",
                        "Si no estás de acuerdo, no utilices los servicios.",
                        "Podemos ofrecer términos adicionales para funciones específicas.",
                    ],
                },
                TermsSection {
                    title: "Elegibilidad y cuentas",
                    bullets: vec![
                        "Debes tener capacidad legal para celebrar este acuerdo.",
                        "Eres responsable de mantener tus credenciales seguras.",
                        "La información proporcionada debe ser precisa y actualizada.",
                        "Podemos solicitar verificaciones adicionales por motivos de seguridad.",
                    ],
                },
                TermsSection {
                    title: "Uso permitido",
                    bullets: vec![
                        "Usa la plataforma solo para fines legítimos y conforme a la ley.",
                        "No intentes eludir la seguridad, automatizar accesos no autorizados o explotar fallas.",
                        "Está prohibido interferir con la disponibilidad o integridad del servicio.",
                    ],
                },
                TermsSection {
                    title: "Contenido y datos",
                    bullets: vec![
                        "Conservas la titularidad de los datos que ingresas.",
                        "Nos otorgas licencia para procesar los datos para operar los servicios.",
                        "Podemos generar métricas agregadas y anonimizadas para mejorar el producto.",
                    ],
                },
                TermsSection {
                    title: "Riesgos de trading",
                    bullets: vec![
                        "El trading de criptoactivos implica riesgo significativo y puede generar pérdidas.",
                        "EpochalQuant no garantiza resultados financieros ni rendimiento futuro.",
                        "Eres el único responsable de decisiones de inversión y configuración de bots.",
                        "Nada aquí constituye asesoramiento financiero, legal o fiscal.",
                    ],
                },
                TermsSection {
                    title: "Suscripciones y pagos",
                    bullets: vec![
                        "Los planes pagos se cobran según la periodicidad elegida.",
                        "Impuestos y tarifas pueden aplicar según tu jurisdicción.",
                        "Las cancelaciones detienen renovaciones futuras, sin reembolso proporcional salvo exigencia legal.",
                        "Podemos modificar precios con aviso razonable.",
                    ],
                },
                TermsSection {
                    title: "Servicios de terceros",
                    bullets: vec![
                        "Integraciones de terceros pueden estar sujetas a términos propios.",
                        "No somos responsables por fallas o datos de terceros.",
                    ],
                },
                TermsSection {
                    title: "Marketplace y licencias de estrategias",
                    bullets: vec![
                        "Al publicar una estrategia, declaras que tienes derechos para compartir la configuración y el contenido enviado.",
                        "Guardar una estrategia en el marketplace otorga solo una licencia limitada, personal y revocable para uso interno en la plataforma.",
                        "Está prohibido revender, redistribuir o republicar estrategias de terceros sin autorización.",
                        "Podemos retirar contenido, limitar acceso y atender reportes de infracción, fraude, abuso o violación de derechos.",
                    ],
                },
                TermsSection {
                    title: "Afiliados y promociones",
                    bullets: vec![
                        "Quienes participen en programas de referencia o afiliación deben divulgar claramente cuando reciban comisión u otro beneficio.",
                        "Está prohibido realizar promesas engañosas, garantías de rentabilidad o declaraciones no verificadas en campañas y publicaciones.",
                    ],
                },
                TermsSection {
                    title: "Disponibilidad y cambios",
                    bullets: vec![
                        "Podemos modificar, suspender o descontinuar funciones para mejorar el servicio.",
                        "No garantizamos disponibilidad continua ni libre de interrupciones.",
                    ],
                },
                TermsSection {
                    title: "Propiedad intelectual",
                    bullets: vec![
                        "La plataforma, marcas y contenidos pertenecen a EpochalQuant o licenciantes.",
                        "No puedes copiar, modificar o redistribuir sin autorización.",
                    ],
                },
                TermsSection {
                    title: "Suspensión y terminación",
                    bullets: vec![
                        "Podemos suspender o terminar cuentas que violen estos términos o representen riesgo.",
                        "Puedes cerrar tu cuenta según lo disponible en la configuración.",
                        "Tras el cierre, algunos datos pueden conservarse por motivos legales.",
                    ],
                },
                TermsSection {
                    title: "Limitación de responsabilidad",
                    bullets: vec![
                        "En la medida permitida por la ley, no respondemos por pérdidas indirectas o lucro cesante.",
                        "No garantizamos precisión de datos de terceros ni ausencia de interrupciones.",
                        "Nuestra responsabilidad total es limitada según lo permitido por la ley.",
                    ],
                },
                TermsSection {
                    title: "Indemnización",
                    bullets: vec![
                        "Aceptas indemnizar a EpochalQuant por violaciones de estos términos o uso indebido.",
                    ],
                },
                TermsSection {
                    title: "Cambios en los términos",
                    bullets: vec![
                        "Podemos actualizar estos términos periódicamente.",
                        "Los cambios relevantes se comunicarán en el sitio o por correo.",
                    ],
                },
                TermsSection {
                    title: "Contacto",
                    bullets: vec![
                        "Para dudas sobre estos términos, usa los canales oficiales del sitio.",
                    ],
                },
            ],
        },
        Language::EnUs => TermsCopy {
            title: "Terms of Service",
            subtitle: "These terms govern use of the EpochalQuant platform and related services.",
            last_updated: "Last updated: February 22, 2026",
            ai_notice: "This text is reviewed periodically by the EpochalQuant team and may be updated when features, processes, or legal requirements change.",
            sections: vec![
                TermsSection {
                    title: "Acceptance of terms",
                    bullets: vec![
                        "By accessing or using the platform, you agree to these terms.",
                        "If you do not agree, do not use the services.",
                        "Additional terms may apply to specific features.",
                    ],
                },
                TermsSection {
                    title: "Eligibility and accounts",
                    bullets: vec![
                        "You must have legal capacity to enter this agreement.",
                        "You are responsible for keeping your credentials secure.",
                        "Information you provide must be accurate and up to date.",
                        "We may request additional verification for security.",
                    ],
                },
                TermsSection {
                    title: "Permitted use",
                    bullets: vec![
                        "Use the platform only for lawful purposes and in compliance with applicable law.",
                        "Do not bypass security, automate unauthorized access, or exploit vulnerabilities.",
                        "Do not interfere with availability, integrity, or performance of the service.",
                    ],
                },
                TermsSection {
                    title: "Content and data",
                    bullets: vec![
                        "You retain ownership of data you input.",
                        "You grant us a license to process data to operate the services.",
                        "We may generate aggregated and anonymized metrics to improve the product.",
                    ],
                },
                TermsSection {
                    title: "Trading risks",
                    bullets: vec![
                        "Crypto trading involves significant risk and may result in losses.",
                        "EpochalQuant does not guarantee financial results or future performance.",
                        "You are solely responsible for investment decisions and bot configurations.",
                        "Nothing here constitutes financial, legal, or tax advice.",
                    ],
                },
                TermsSection {
                    title: "Subscriptions and payments",
                    bullets: vec![
                        "Paid plans are billed according to the chosen billing cycle.",
                        "Taxes and fees may apply based on your jurisdiction.",
                        "Cancellations stop future renewals and do not trigger prorated refunds unless legally required.",
                        "We may change pricing with reasonable notice.",
                    ],
                },
                TermsSection {
                    title: "Third-party services",
                    bullets: vec![
                        "Third-party integrations may be subject to their own terms.",
                        "We are not responsible for third-party services or data.",
                    ],
                },
                TermsSection {
                    title: "Marketplace content and strategy licenses",
                    bullets: vec![
                        "When you publish a strategy, you represent that you have the rights needed to share the submitted configuration and content.",
                        "Saving a marketplace strategy grants only a limited, personal, revocable license for internal use on the platform.",
                        "You may not resell, redistribute, or republish another user's strategy without permission.",
                        "We may remove content, restrict access, and respond to infringement, fraud, abuse, or rights-violation reports.",
                    ],
                },
                TermsSection {
                    title: "Affiliates and promotions",
                    bullets: vec![
                        "Anyone participating in referral or affiliate programs must clearly disclose when they receive commissions or other incentives.",
                        "Misleading earnings claims, guaranteed-return statements, and unsubstantiated promotional claims are prohibited.",
                    ],
                },
                TermsSection {
                    title: "Availability and changes",
                    bullets: vec![
                        "We may modify, suspend, or discontinue features to improve the service.",
                        "We do not guarantee continuous or uninterrupted availability.",
                    ],
                },
                TermsSection {
                    title: "Intellectual property",
                    bullets: vec![
                        "The platform, trademarks, and content belong to EpochalQuant or licensors.",
                        "You may not copy, modify, or redistribute without permission.",
                    ],
                },
                TermsSection {
                    title: "Suspension and termination",
                    bullets: vec![
                        "We may suspend or terminate accounts that violate these terms or pose risk.",
                        "You may close your account as available in settings.",
                        "After termination, some data may be retained for legal reasons.",
                    ],
                },
                TermsSection {
                    title: "Limitation of liability",
                    bullets: vec![
                        "To the extent permitted by law, we are not liable for indirect losses or lost profits.",
                        "We do not guarantee third-party data accuracy or uninterrupted service.",
                        "Our total liability is limited as permitted by applicable law.",
                    ],
                },
                TermsSection {
                    title: "Indemnification",
                    bullets: vec![
                        "You agree to indemnify EpochalQuant for violations of these terms or misuse.",
                    ],
                },
                TermsSection {
                    title: "Changes to terms",
                    bullets: vec![
                        "We may update these terms periodically.",
                        "Material changes will be communicated on the site or by email.",
                    ],
                },
                TermsSection {
                    title: "Contact",
                    bullets: vec![
                        "For questions about these terms, use the official support channels listed on the site.",
                    ],
                },
            ],
        },
    }
}

#[component]
pub fn TermsPage(lang: Language) -> Element {
    let language = lang;
    let copy = terms_copy(language);
    let seo_content = terms_seo(language);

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
                        i { class: "fa fa-balance-scale" }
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
                            Link { class: "legal-meta-link", to: Route::PrivacyRoute { lang: language }, "Privacy Policy" }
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
