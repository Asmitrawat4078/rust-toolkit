use serde_json::json;
use wear_reducer::reduce;
#[test]
fn first_tie_and_tail() {
    let rows = [json!([0, 2, "a"]), json!([1, 2, "b"]), json!([2, 1, "a"])];
    assert_eq!(
        reduce(&rows, "max", 2).unwrap(),
        vec![rows[0].clone(), rows[2].clone()]
    );
    assert_eq!(
        reduce(&rows, "min", 2).unwrap(),
        vec![rows[0].clone(), rows[2].clone()]
    );
}
#[test]
fn average_truncates_timestamps() {
    let rows = [json!([-4, 1, "a"]), json!([-1, 2, "b"])];
    assert_eq!(
        reduce(&rows, "avg", 2).unwrap(),
        vec![json!([-2, 1.5, "a"])]
    );
}
#[test]
fn validates_strategy_and_input() {
    assert!(reduce(&[], "invalid", 1).is_err());
    assert!(reduce(&[json!(["x", 1, "a"])], "min", 1).is_err());
    assert_eq!(reduce(&[], "min", 1).unwrap().len(), 0);
}

#[test]
fn divides_integer_sum_before_rounding() {
    let rows = [
        json!([4518604345543430_i64, 4518604345543430_i64, "a"]),
        json!([7815145856659017_i64, 7815145856659017_i64, "a"]),
        json!([7563163227281912_i64, 7563163227281912_i64, "a"]),
    ];
    assert_eq!(
        reduce(&rows, "avg", 3).unwrap(),
        vec![json!([6632304476494786_i64, 6632304476494786_f64, "a"])]
    );
}

#[test]
fn validates_original_integer_before_float_conversion() {
    for n in [-9007199254740993_i64, 9007199254740993_i64] {
        assert!(reduce(&[json!([n, 0, "a"])], "max", 1).is_err());
        assert!(reduce(&[json!([0, n, "a"])], "avg", 2).is_err());
    }
}
