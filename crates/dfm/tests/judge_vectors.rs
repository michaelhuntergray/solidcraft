use dfm::judge::{Limit, Outcome, judge, judge_ratio, worst};
use serde::{Deserialize, Deserializer};

const VECTORS: &str = include_str!("../../../experiments/dfm-rattle/judge/tests/vectors.jsonl");

fn nullable_u32<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    Option::deserialize(deserializer)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorLimit {
    #[serde(deserialize_with = "nullable_u32")]
    min: Option<u32>,
    #[serde(deserialize_with = "nullable_u32")]
    max: Option<u32>,
    binding: bool,
}

impl From<VectorLimit> for Limit {
    fn from(limit: VectorLimit) -> Self {
        Self { min: limit.min, max: limit.max, binding: limit.binding }
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Vector {
    Judge {
        #[serde(deserialize_with = "nullable_u32")]
        measured: Option<u32>,
        limit: VectorLimit,
        expect: Outcome,
    },
    JudgeRatio {
        #[serde(deserialize_with = "nullable_u32")]
        part: Option<u32>,
        #[serde(deserialize_with = "nullable_u32")]
        whole: Option<u32>,
        limit: VectorLimit,
        expect: Outcome,
    },
    Worst {
        a: Outcome,
        b: Outcome,
        expect: Outcome,
    },
}

#[test]
fn rust_matches_every_b1_vector() {
    assert!(VECTORS.ends_with('\n'), "B1 requires newline-terminated rows");
    let rows = VECTORS.bytes().filter(|&byte| byte == b'\n').count();
    assert!(rows > 0, "B1 vector file is empty");
    let mut checked = 0;
    for (index, line) in VECTORS.lines().enumerate() {
        let row = index + 1;
        let vector = serde_json::from_str(line).unwrap_or_else(|error| panic!("B1 row {row}: {error}"));
        let (actual, expected) = match vector {
            Vector::Judge { measured, limit, expect } => (judge(measured, limit.into()), expect),
            Vector::JudgeRatio { part, whole, limit, expect } => (judge_ratio(part, whole, limit.into()), expect),
            Vector::Worst { a, b, expect } => (worst(a, b), expect),
        };
        assert_eq!(actual, expected, "B1 row {row}");
        checked += 1;
    }
    assert_eq!(checked, rows);
}
