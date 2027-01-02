//! Columns and tables of polars. The kinds of columns in them are features of `polars-core`: CI has the whole command.
#![cfg(feature = "polars")]

use polars_core::df;
use polars_core::prelude::*;
use vizers::{Artist, Bars, Columns, Data, Line, Scatter, Tabular, Values};

fn artists<T: Artist + 'static>(figure: &mut vizers::Figure) -> Vec<&T> {
    let ax = figure.ax(0);
    ax.artists.iter().filter_map(|a| a.get()).collect()
}

fn numbers(series: Series) -> Vec<f64> {
    match Data::from(&series) {
        Data::Numbers(v) => v,
        other => panic!("{other:?} are no numbers"),
    }
}

#[test]
fn numbers_of_every_kind() {
    let v = numbers(Series::new("a".into(), [Some(1_i32), None, Some(3)]));
    assert!(v[0] == 1.0 && v[1].is_nan() && v[2] == 3.0);
    assert_eq!(numbers(Series::new("a".into(), [1.5_f32])), [1.5]);
    assert_eq!(numbers(Series::new("a".into(), [true, false])), [1.0, 0.0]);
    let small = Series::new("a".into(), [200_u32]).cast(&DataType::UInt8);
    assert_eq!(numbers(small.unwrap()), [200.0]);
    let money = Series::new("a".into(), ["1.25"]).cast(&DataType::Decimal(10, 2));
    assert_eq!(numbers(money.unwrap()), [1.25]);
    assert!(numbers(Series::new_null("a".into(), 2))[1].is_nan());
    let hours = Series::new("a".into(), [43_200_000_i64]);
    let hours = hours.cast(&DataType::Duration(TimeUnit::Milliseconds));
    assert_eq!(numbers(hours.unwrap()), [0.5]);
}

#[test]
fn names_and_dates() {
    let words = Series::new("a".into(), [Some("б"), None]);
    assert_eq!(Data::from(&words), Data::from(["б", ""]));
    let kinds = Categories::global();
    let sorts = words.cast(&DataType::Categorical(kinds.clone(), kinds.mapping()));
    assert_eq!(Data::from(&sorts.unwrap()), Data::from(["б", ""]));
    let days = Series::new("a".into(), [20_454_i32]).cast(&DataType::Date);
    assert_eq!(
        Data::from(&days.unwrap()),
        Data::Dates(vec![20_454.0], None)
    );
    for (unit, day) in [
        (TimeUnit::Milliseconds, 86_400_000_i64),
        (TimeUnit::Microseconds, 86_400_000_000),
        (TimeUnit::Nanoseconds, 86_400_000_000_000),
    ] {
        let when = Series::new("a".into(), [day * 3 / 2]).cast(&DataType::Datetime(unit, None));
        assert_eq!(Data::from(&when.unwrap()), Data::Dates(vec![1.5], None));
    }
}

#[test]
fn columns_go_into_charts() {
    let table = df!("x" => [1, 2, 3], "y" => [Some(2.0), None, Some(5.0)]).unwrap();
    let mut figure = vizers::Figure::subplots(1, 1);
    let x = table.column("x").unwrap();
    let ax = figure.ax(0);
    ax.plot(x, table.column("y").unwrap()).unwrap();
    ax.scatter(x.as_materialized_series(), x).unwrap();
    assert_eq!(artists::<Line>(&mut figure)[0].x, [1.0, 2.0, 3.0]);
    assert_eq!(artists::<Scatter>(&mut figure)[0].y, [1.0, 2.0, 3.0]);
}

#[test]
fn tables_are_the_same_charts_as_columns_of_your_own() {
    let (month, city, sold) = (
        ["I", "II", "I", "II"],
        ["Київ", "Київ", "Львів", "Львів"],
        [3, 4, 5, 6],
    );
    let theirs = df!("місяць" => month, "місто" => city, "продажі" => sold).unwrap();
    let own = Columns::new([
        ("місяць", month.into()),
        ("місто", city.into()),
        ("продажі", sold.into()),
    ]);
    let own = own.unwrap();
    fn draw(table: &impl Tabular) -> Vec<u8> {
        let chart = table.vizers().bar("місяць", "продажі").unwrap();
        let figure = chart.by("місто").unwrap().figure().unwrap();
        let svg = figure.to_bytes(
            vizers::FileFormat::named("svg").unwrap(),
            &Default::default(),
        );
        svg.unwrap()
    }
    assert_eq!(draw(&theirs), draw(&own));
}

#[test]
fn all_columns_of_numbers_but_not_of_yes_and_no() {
    let table = df!("a" => [1, 2], "b" => [0.5, 1.5], "c" => ["x", "y"], "d" => [true, false]);
    let table = table.unwrap();
    let chart = table.vizers().bar("c", Values::Numeric).unwrap();
    let mut figure = chart.figure().unwrap();
    let bars = artists::<Bars>(&mut figure);
    let names: Vec<&str> = bars.iter().map(|b| b.common.label.as_str()).collect();
    assert_eq!(names, ["a", "b"]);
    let error = table.vizers().line("z", "a").err().unwrap().to_string();
    assert_eq!(
        error,
        "the table has no column \"z\": it has \"a\", \"b\", \"c\", \"d\""
    );
}

#[test]
fn what_has_no_place_in_a_chart() {
    let lists = Series::new("a".into(), [Series::new("".into(), [1, 2])]);
    assert!(numbers(lists.clone())[0].is_nan());
    let table = DataFrame::new_infer_height(vec![lists.into()]).unwrap();
    let error = table
        .vizers()
        .line(None, "a")
        .unwrap()
        .figure()
        .err()
        .unwrap();
    assert!(error.to_string().contains("no place in a chart"), "{error}");
}
