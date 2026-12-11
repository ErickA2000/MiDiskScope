//! Texto de cada motivo por el que no se limpió algo.

use gpui_kit::TestAppContext;

use super::*;

fn incident(reason: Reason, path: Option<&str>, count: usize) -> Incident {
    Incident {
        rule: "thumbnails".into(),
        reason,
        path: path.map(Into::into),
        count,
    }
}

#[gpui_kit::test]
fn every_reason_has_a_translated_text(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let incidents = [
        incident(Reason::InUse, Some("/x"), 2),
        incident(Reason::PermissionDenied, None, 1),
        incident(Reason::PermissionDenied, Some("/x"), 3),
        incident(Reason::Cancelled, None, 1),
        incident(Reason::AppOpen("Firefox".into()), None, 1),
        incident(Reason::Protected, Some("/x"), 1),
        incident(Reason::NoHelper, None, 1),
        incident(Reason::Error(String::new()), None, 1),
    ];
    cx.update(|cx| {
        for incident in &incidents {
            let text = reason_text(incident, cx);
            assert!(!text.is_empty());
            assert!(
                !text.starts_with("clean-") && !text.starts_with("explore-"),
                "{text}"
            );
        }
        let app = reason_text(&incidents[4], cx);
        assert!(app.contains("Firefox"));
    });
}

#[gpui_kit::test]
fn error_messages_are_shown_as_they_are_with_their_count(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| {
        let one = incident(Reason::Error("boom".into()), Some("/x"), 1);
        let many = incident(Reason::Error("boom".into()), Some("/x"), 3);
        assert_eq!(reason_text(&one, cx), "boom");
        assert_eq!(reason_text(&many, cx), "3 × boom");
    });
}
