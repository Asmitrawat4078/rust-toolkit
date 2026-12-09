# README Anything v0.2 — fresh repository retest

I ran v0.1.0 and v0.2.0 on the **same eight fresh public GitHub checkouts**, separately from the original eight. All repository links below are pinned to the revisions tested. Results describe this small sample, not all GitHub projects.

| Metric | v0.1 | v0.2 |
| --- | ---: | ---: |
| Repos with separately documented components | 0/8 | 4/8 (6 components) |
| Repos with labeled maintainer guidance | 0/8 | 6/8 |
| Clear project overview with original README present, manual review | 5/8 | 7/8 |
| Mission or purpose found without the root README | 1/8 | 2/8 |
| Diagram and source chart included | 8/8 | 8/8 |
| README Doctor static checks, zero findings on each build | 77 | 99 |

**Main takeaway:** v0.2 is a better draft generator, especially for multi-package projects. It still cannot reliably infer purpose when nothing in the local metadata states it. The explicit project hint is the reliable fallback. The retained guidance is a labeled excerpt, not a full migration of the original setup instructions.

## Fresh sample

| Repo | Improvement or remaining gap |
| --- | --- |
| [cascala/galileo](https://github.com/cascala/galileo/blob/4cb9c25da2f148c1440f3827838d54649e56608d/README.md) (Rust) | Found the VS Code extension’s separate Node manifest and working directory. The main Rust overview and commands were already correct. |
| [apimartkc23pbzn/api-proxy-comparison](https://github.com/apimartkc23pbzn/api-proxy-comparison/blob/1976f161f1696a672a7817035aabb6bb02ccb0ac/README.md) (Python) | Carried forward some maintainer guidance, but still picked a navigation line instead of a good overview. This is the remaining weak case. |
| [Saboo24/Portfolio11](https://github.com/Saboo24/Portfolio11/blob/1348d4c922ef5bcfa068d9d07646c9b6546c3550/README.md) (JavaScript) | Kept the React portfolio overview and surfaced the maintainer’s run guidance. No new component was needed. |
| [iamaamir/system-one](https://github.com/iamaamir/system-one/blob/929471e0f9208648e79fe8ca388f2dda48865580/README.md) (TypeScript) | Identified two nested packages with working directories and retained the maintainer’s setup excerpts. |
| [cgrates/fsock](https://github.com/cgrates/fsock/blob/094bc3a492336f319739973c8e9b1ebf5c86c2ec/README.md) (Go) | Recovered the project purpose from its descriptive heading instead of the copyright notice. Found the documented install example. |
| [TDesjardins/gwt-ol](https://github.com/TDesjardins/gwt-ol/blob/fe10b0ca1d628c814b7d05f55c655c63b2a99f0c/README.md) (Java) | Identified the client and demo Maven modules. Recovered the project purpose from the POM even after removing the README. |
| [GGgRain/Unreal-Volt](https://github.com/GGgRain/Unreal-Volt/blob/994ef76d08202121570f58a7756383576047e633/README.md) (C++) | Kept the original project overview. It still has no generated build or setup instructions for this Unreal project. |
| [amuta/kumi](https://github.com/amuta/kumi/blob/f3b1be9b6a881e1fa2fa84e42f1b64d51ada6fd1/README.md) (Ruby) | Identified the VS Code extension and kept the Ruby DSL overview; the draft still does not recreate the DSL usage examples. |

## Checks against the original benchmark

- [Threaddit](https://github.com/StarKhan6368/threaddit/blob/6f1c42e1e8ec50aa242249a8974e3c2680854969/README.md): the upgraded draft shows distinct frontend and backend directories and the maintainer’s setup guidance.
- [LightClone](https://github.com/SIRHAMY/light-clone/tree/76de8e18e7a58509b45386f7f97314483312a9af): both license files are now linked.
- [ElanTouchpad Driver](https://github.com/EMlyDinEsHMG/ElanTouchpad-Driver/tree/14bb3b278f6308fbfb78b2bb333f2b4dad9fa2b4): detects the Xcode project without guessing a build command.
- [Advent of Code Ruby](https://github.com/gchan/advent-of-code-ruby/blob/426a147cd8cad898ce8dd353c7970c1c468db446/README.md): extracts the project description even though the opening paragraph contains links.

## Method and verification

One repository per language, using the original benchmark’s public individual-account search filters, a different seed (**20261209**), and explicit exclusion of all original sample repositories. The first Python candidates outside the general software documentation scope were screened out before comparison. Both versions ran against the same pinned fresh inputs, with and without conventional root README files. The original READMEs were restored in the scratch copies. The fresh sample also informed final tuning of the overview filter, so it is **not** an untouched held-out evaluation.

README Doctor checked local links and recognized command patterns in generated output. It did not execute setup procedures. I did not run any sampled project's setup commands, contact anyone, or change any upstream repository. All 15 shipped CLI tests, formatting, and Clippy checks passed on Linux. Native Windows execution is not verified.
