crates/app/src/hud/
===================

The performance overlay and the keys on the screen, drawn by the app itself
(Direct2D into windows a click goes through), without a browser engine.

- mod.rs     what is shown, and the one thread that shows it
- layout.rs  where each value and each key goes; the page has the same places
             (frontend/src/keyboard/places.json)
- readout.rs the values of the overlay as text
- paint.rs   draws both into a picture in memory
- window.rs  the windows on each monitor, and when they are painted
