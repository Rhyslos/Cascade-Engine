# Animations of 3D models

Drawn and signed off by the project lead on 2026-12-27, for part two of the [3D tools' plan](../../3d-tools-plan.md).

| File | What it shows |
|---|---|
| `animation.png` | **An animation** on its model's page: the timeline under the stage, trimmed by its gold ends, with where its feet are down, moments, what code hears and what it strikes; its settings on the right. |
| `mix.png` | **A mix** of animations on that page: by one number on a line, such as walking into running by how fast it goes, or by two on a square, such as walking sideways. |
| `states.png` | **A page of states:** what plays in each, arrows saying when one goes to another, and a second part that plays over some bones, such as the arms. |

**What's agreed:**

- **Its file is never changed.** Trimming, speed and all that happens in it are kept beside the file, for every one of the model.
- **Where a foot stands still is found by itself,** and can be changed by hand. Steps are heard there, and feet stay put on slopes.
- **Code asks for something on a page of states,** `entity.ask(Ask.Jump)`, and that waits a moment for an arrow it can take, so a press just before landing still counts.
- **Code that plays an animation itself comes first:** the page of states lets go until that's over.
