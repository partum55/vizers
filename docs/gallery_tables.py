"""Draws charts of tables of polars with vizers itself: `python docs/gallery_tables.py [directory]`. The data is invented."""

import datetime as dt
import math
import pathlib
import sys

import polars as pl

import vizers
import vizers.pyplot as plt

MONTHS = [dt.date(2026, month, 1) for month in range(1, 13)]
CITIES = {"Київ": (40, 5, 1.0), "Львів": (22, 7, 0.7), "Одеса": (30, 2, 1.4)}


def sales():
    """A long table: a row for each month in each city, in no order."""
    rows = [
        {"місяць": month, "місто": city, "продажі": round(start + grows * i + 6 * math.sin(i * waves))}
        for city, (start, grows, waves) in CITIES.items()
        for i, month in enumerate(MONTHS)
    ]
    return pl.DataFrame(rows[::5] + rows[1::5] + rows[2::5] + rows[3::5] + rows[4::5])


def students():
    """A row for each student."""
    chance = lambda i, k: math.sin(i * k) + math.sin(i * k * 1.7) + math.sin(i * k * 0.37)
    rows = [
        {
            "курс": i % 4 + 1,
            "форма": "очна" if i * 7 % 10 < 6 else "заочна",
            "годин": 14 + 3 * chance(i, 12.9) + (3 if i * 7 % 10 < 6 else 0),
            "бал": 72 + 5 * chance(i, 12.9) + 5 * chance(i, 78.2) + (6 if i * 7 % 10 < 6 else 0),
        }
        for i in range(240)
    ]
    return pl.DataFrame(rows, schema_overrides={"форма": pl.Enum(["очна", "заочна"])})


def gallery(style):
    fig, axes = plt.subplots(3, 3, figsize=(15, 11.5), style=style)
    at = iter(axes.flat)
    sold, people = sales(), students()
    quarters = sold.with_columns(pl.format("{} кв.", pl.col("місяць").dt.quarter()).alias("квартал"))
    quarters = quarters.group_by("квартал", "місто").agg(pl.col("продажі").sum()).sort("квартал", "місто")
    whole = sold.group_by("місто").agg(pl.col("продажі").sum()).sort("продажі", descending=True)

    sold.vizers.line("місяць", "продажі", by="місто", title="line(by=)", ax=next(at))
    quarters.vizers.bar("квартал", "продажі", by="місто", title="bar(by=)", ax=next(at))
    sold.vizers.area("місяць", "продажі", by="місто", title="area(by=)", ax=next(at))
    people.vizers.scatter("годин", "бал", by="форма", title="scatter(by=)", ax=next(at))
    people.vizers.boxplot("курс", "бал", by="форма", title="boxplot(x, y, by=)", ax=next(at))
    people.vizers.hist("бал", by="форма", bins=14, title="hist(by=)", ax=next(at))
    whole.vizers.barh("місто", "продажі", title="barh()", ax=next(at))
    people.vizers.violinplot(y="годин", by="курс", title="violinplot(by=)", ax=next(at))
    quarters.pivot("місто", index="квартал").vizers.bar("квартал", stacked=True, title="Широка таблиця", ax=next(at))
    return fig


if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "assets")
    out.mkdir(parents=True, exist_ok=True)
    vizers.dates.set_language("uk")
    for name in plt.style.available if len(sys.argv) > 1 else ["simple"]:
        gallery(name).savefig(out / f"tables-{name}.png", dpi=100, transparent=False)
