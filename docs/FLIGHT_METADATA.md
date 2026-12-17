# Flight metadata experiment

Default off: REZ_FLIGHT_METADATA=1 enables after restart, only in non-diagnostic builds. Independent of the older CPU master. Diagnostics always use the baseline.

Put TEST_A_FLIGHT.cmd and TEST_B_FLIGHT.cmd beside PLAY.cmd in the installed version folder. A disables this experiment; B enables it. Both disable the older CPU experiments and use the same engine and settings. The flag is preserved by the environment allowlist and excluded from shader-cache identity.

The four changes avoid diagnostic helper metadata, filter already-waited flights, defer non-owned metadata when already ordered, and omit duplicate diagnostic membership. Actual ownership, original title-order bracket floor and layer-owned eager metadata are preserved.

Compare warmed native FPS, frame-time percentiles and identical driving routes/settings. Check roads, shadows, streaming and XeSS. No gameplay benefit or parity has yet been measured. Use A to revert.
