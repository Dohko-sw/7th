# vram-trend

Three readers of `logs\play.log.err` for a long session, to say what grows and what burns CPU.

```powershell
python -I tools\vram-trend\vram_trend.py "C:\Game\<install>\logs\play.log.err"
python -I tools\vram-trend\card_trend.py "C:\Game\<install>\logs\play.log.err"
python -I tools\vram-trend\cpu_trend.py "C:\Game\<install>\logs\play.log.err"
```

- `vram_trend.py`: every `vram_minute_summary` field (one line a minute), first value, last value, delta and slope per minute, largest delta first. A pool that climbs for the whole session is the one to pursue (see `docs/dohko-changes.md` for which field watches which candidate).
- `card_trend.py`: the system's count of the card's memory (`card memory, the system's count`, every 5 s) beside the layer's own per-pool account (`hostmem=... card N MiB (free F; ...)`, once a minute), and the residual between them (the driver's, DLSS's and Streamline's own memory).

- `cpu_trend.py`: the `cpu_minute_summary` lines (one a minute): cores busy per minute, the layer's named threads against the title's unnamed ones, and the busiest threads over the session.

All three take the file as an argument and write nothing.
