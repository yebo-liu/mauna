---
title: Kestrel Spit
tags: [dunes, fieldwork]
status: drafting
---

# Kestrel Spit

Ten drone surveys of one dune field, 2015 to 2024. The draft cites [@halvorsen2018] for the hazard and [[Wind record]] for the forcing. Still to write: [[Vegetation maps]]. #dunes

> [!warning] Datum
> The 2016 survey is in the **old** height datum. Add 0.31 m before differencing.

> [!note]- Why the northern transects
> They lost their marram grass in 2013.

## Next

- [x] Crest positions for all ten surveys
- [x] Hourly winds, see [[Wind record#Gaps]]
- [ ] Uncertainty of the mean rate ==before Friday==

```python
def flux(u, threshold=0.24, c=1.8):
    """Potential sand flux from the shear velocity (m/s)."""
    return c * u**3 if u > threshold else 0.0
```

| Transect | What the surveys show | Rate (m/yr) |
|:---------|:----------------------|------------:|
| North | Bare crests moving inland every year, fastest after the winter storms of 2019 and 2022 | 5.6 |
| South | Little change where the grass holds | 2.3 |
