# 14:02 · Why do two winters stand out?

> Crest migration jumps in 2020-21 and 2021-22. Is that the wind, or an error in the surveys?

**The wind, for the most part.** Both winters had about twice the usual hours above the threshold for sand transport, and the surveys on either side of them agree on stable ground.

## What I checked

- Control points on the car park moved by less than 2 cm in every survey
- The crest picks do not depend on who made them
- [x] Datum of the 2016 survey, corrected by 0.31 m

## The numbers

| Winter | Hours above threshold | Migration (m/yr) |
|:-------|----------------------:|-----------------:|
| 2019-20 | 212 | 4.0 |
| 2020-21 | 388 | 4.6 |
| 2021-22 | 431 | 5.8 |
| 2022-23 | 205 | 3.9 |

## What is left over

The first winter was nearly as windy as the second, yet the crests moved little further than usual. Rain is the likeliest reason: wet sand needs a stronger wind.

# 14:10 · Can you test the rain idea?

> Use the hourly record. Leave out the hours after rain and compare again.

Yes. Dropping the six hours after any rain brings the two winters apart, as the crests suggest.

## The code

```python
def dry_hours(wind, rain, threshold=0.24, wait=6):
    """Hours that can move sand: windy, and dry."""
    wet = rain.rolling(f"{wait}h").sum() > 0
    return ((wind > threshold) & ~wet).sum()

for winter, hours in record.groupby("winter"):
    print(winter, dry_hours(hours.wind, hours.rain))
```

## The result

| Winter | All windy hours | Dry windy hours |
|:-------|----------------:|----------------:|
| 2020-21 | 388 | 221 |
| 2021-22 | 431 | 402 |

> [!warning] One station
> The rain gauge is 4 km inland. A shower on the spit can miss it.

# 14:21 · What should the paper say?

> Two sentences for the discussion, no more.

*Migration was fastest in the winter of 2021-22, when the wind stayed above the threshold for 402 dry hours. The winter before was almost as windy but wetter, and the crests moved little faster than average.*

## Before you send it

1. Add the rain gauge to Methods
2. Say that six hours is a choice, and that four or eight give the same order
3. Cite [@halvorsen2018] for the threshold
