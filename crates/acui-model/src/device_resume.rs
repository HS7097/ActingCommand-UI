// SPDX-License-Identifier: GPL-3.0-only
//! #524 509x: one press of a device row's "resume the whole instance": its members sent one after
//! another, and the lines the row says of those it did not resume. No words of its own: the
//! templates come from `acui-app`'s tables.
//!
//! Why one after another: each lift reconnects its application, and that reconnect waits for the
//! instance in its one queue for 3 s at most (Runtime `CONNECTION_PREPARATION_CLAIM_WAIT_MS`,
//! contract `runtime.rs` 213, runtime-host `host/resource_close.rs` 2227-2258 at cc428e68) and is
//! refused `lease_queue_expired` past it, its pause kept. On 12-14 at 13:06 three members sent at
//! once on one phone: two were resumed, and the third waited behind both reconnects and was
//! refused.

use std::collections::VecDeque;

/// The code of a lift whose reconnect waited for the instance in vain.
pub const LEASE_QUEUE_EXPIRED: &str = "lease_queue_expired";

/// The members of one press, one at a time: the one whose answer it waits for, and those still to
/// send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeChain {
    current: Option<String>,
    rest: VecDeque<String>,
}

impl ResumeChain {
    /// A press over `members`, in the order the row lists them.
    pub fn new(members: impl IntoIterator<Item = String>) -> Self {
        Self { current: None, rest: members.into_iter().collect() }
    }

    /// The next member to send: the first left whose card offers the resume now (`offered`),
    /// passing over those that do not; it is then the one waited for. None while an answer is
    /// waited for, and once none is left.
    pub fn next(&mut self, offered: impl Fn(&str) -> bool) -> Option<String> {
        if self.current.is_some() {
            return None;
        }
        while let Some(alias) = self.rest.pop_front() {
            if offered(&alias) {
                self.current = Some(alias.clone());
                return Some(alias);
            }
        }
        None
    }

    /// An answer landed for `alias`: whether it was the one waited for, so that the press goes on.
    /// Another member's (its own card pressed meanwhile) changes nothing.
    pub fn landed(&mut self, alias: &str) -> bool {
        if self.current.as_deref() == Some(alias) {
            self.current = None;
            true
        } else {
            false
        }
    }

    /// The member whose answer is waited for, if any.
    pub fn waits_for(&self) -> Option<&str> {
        self.current.as_deref()
    }
}

/// What one member's resume came to, as the device row tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeLanded {
    /// Its pause is lifted.
    Resumed,
    /// The Runtime refused it, under this code.
    Refused(String),
    /// Anything else that left it paused (never sent, sent and answered by nothing, a Runtime that
    /// does not know it), already in the words its card says it with.
    NotLifted(String),
}

/// The templates the row's lines are made of, from `acui-app`'s tables (`{}` filled left to right).
#[derive(Debug, Clone, Copy)]
pub struct MissWords<'a> {
    /// A member not resumed: its name, then why.
    pub line: &'a str,
    /// Why, of a refusal with no words of its own: the code's words, then the code.
    pub refused: &'a str,
    /// Why, of `lease_queue_expired`: the instance was taken, the pause is kept, press again
    /// once it is free.
    pub busy: &'a str,
}

/// One line for each member `landed` did not resume, in its order; `short` gives a code's words.
pub fn miss_lines(
    landed: &[(String, ResumeLanded)],
    words: &MissWords<'_>,
    short: impl Fn(&str) -> String,
) -> Vec<String> {
    landed
        .iter()
        .filter_map(|(member, landed)| {
            let why = match landed {
                ResumeLanded::Resumed => return None,
                ResumeLanded::Refused(code) if code == LEASE_QUEUE_EXPIRED => words.busy.to_owned(),
                ResumeLanded::Refused(code) => fill(words.refused, &[&short(code), code]),
                ResumeLanded::NotLifted(text) => text.clone(),
            };
            Some(fill(words.line, &[member, &why]))
        })
        .collect()
}

/// `{}` filled left to right, as `acui-app`'s own `fill` does.
fn fill(template: &str, values: &[&str]) -> String {
    let mut text = String::with_capacity(template.len());
    let mut rest = template;
    for value in values {
        match rest.split_once("{}") {
            Some((head, tail)) => {
                text.push_str(head);
                text.push_str(value);
                rest = tail;
            }
            None => break,
        }
    }
    text.push_str(rest);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_A: &str = "app-a";
    const APP_B: &str = "app-b";
    const APP_C: &str = "app-c";

    /// The Chinese table's templates as `acui-app` holds them.
    const ZH: MissWords<'static> = MissWords {
        line: "{} 没恢复成：{}",
        refused: "{}（{}）",
        busy: "这台实例正被占着，这个应用的暂停没解掉；等它空下来再按一次",
    };

    fn members() -> Vec<String> {
        [APP_A, APP_B, APP_C].map(str::to_owned).to_vec()
    }

    #[test]
    fn the_members_go_one_after_another_each_once_the_one_before_answered() {
        let mut chain = ResumeChain::new(members());
        assert_eq!(chain.next(|_| true).as_deref(), Some(APP_A));
        // Nothing more goes while its answer is waited for.
        assert_eq!(chain.next(|_| true), None);
        assert_eq!(chain.waits_for(), Some(APP_A));
        // Another member's answer (its own card pressed) does not take the press on.
        assert!(!chain.landed(APP_B));
        assert_eq!(chain.next(|_| true), None);
        assert!(chain.landed(APP_A));
        assert_eq!(chain.next(|_| true).as_deref(), Some(APP_B));
        assert!(chain.landed(APP_B));
        assert_eq!(chain.next(|_| true).as_deref(), Some(APP_C));
        assert!(chain.landed(APP_C));
        assert_eq!(chain.next(|_| true), None);
        assert_eq!(chain.waits_for(), None);
    }

    #[test]
    fn a_member_its_card_does_not_offer_the_resume_is_passed_over() {
        let mut chain = ResumeChain::new(members());
        let offered = |alias: &str| alias != APP_B;
        assert_eq!(chain.next(offered).as_deref(), Some(APP_A));
        assert!(chain.landed(APP_A));
        assert_eq!(chain.next(offered).as_deref(), Some(APP_C));
        assert!(chain.landed(APP_C));
        assert_eq!(chain.next(offered), None);
        // None offered at all: nothing goes.
        assert_eq!(ResumeChain::new(members()).next(|_| false), None);
    }

    /// The three answers of 12-14 13:06: resumed, refused `lease_queue_expired`, resumed.
    #[test]
    fn of_today_s_three_answers_the_row_names_the_refused_one_and_why() {
        let landed = vec![
            (APP_A.to_owned(), ResumeLanded::Resumed),
            (APP_C.to_owned(), ResumeLanded::Refused(LEASE_QUEUE_EXPIRED.to_owned())),
            (APP_B.to_owned(), ResumeLanded::Resumed),
        ];
        let lines = miss_lines(&landed, &ZH, |_| "（不该用到）".to_owned());
        assert_eq!(
            lines,
            vec![format!("{APP_C} 没恢复成：这台实例正被占着，这个应用的暂停没解掉；等它空下来再按一次")]
        );
        assert!(!lines.iter().any(|line| line.contains(APP_A) || line.contains(APP_B)));
    }

    #[test]
    fn another_refusal_says_its_code_s_words_and_code_and_the_rest_their_card_s_words() {
        let landed = vec![
            (APP_A.to_owned(), ResumeLanded::Refused("scheduling_pause_revision_mismatch".to_owned())),
            (APP_B.to_owned(), ResumeLanded::NotLifted("结果未确认，以现状为准；没有重发".to_owned())),
        ];
        let lines = miss_lines(&landed, &ZH, |code| format!("{code} 的白话"));
        assert_eq!(
            lines,
            vec![
                format!(
                    "{APP_A} 没恢复成：scheduling_pause_revision_mismatch 的白话（scheduling_pause_revision_mismatch）"
                ),
                format!("{APP_B} 没恢复成：结果未确认，以现状为准；没有重发"),
            ]
        );
        assert!(miss_lines(&[(APP_C.to_owned(), ResumeLanded::Resumed)], &ZH, |_| String::new())
            .is_empty());
    }
}
