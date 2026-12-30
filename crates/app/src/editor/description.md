# app/src/editor

The editor (`Editor`): one bar across the top, the Level list on the left, the page in front in the middle, Properties on the right, the bottom panel and the status bar. Its shared parts come from `ui/`.

## Already here, use it

- **What's in front:** `Editor::front` and `in_front` (`doc_tabs.rs`): a new page is one more `Front`
- **A change to the level, one step to undo:** change `world`, then `Editor::commit("Move Knight")`
- **A card's change, held while a field is dragged:** `Pending` and `keep_step` (`properties.rs`)
- **Undo for a file open on a page:** `Steps` (`steps.rs`)
- **Whether code is a flow, and its icon:** `is_flow` (`flow_files.rs`), `code_icon` (`code_cards.rs`)
| `picture_card3d.rs` | How a 3D level's picture is finished: the project's looks, *The picture* card that gives a level one and changes it, and the line that compares it with none. |
- **Changing a kind of file wherever it is:** `rewrite`, and every level, `Editor::change_every_level` (`piece_names.rs`)
- **A new file and its name:** `ask_name` and `NewFile` (`new_files.rs`)
- **A name code can use:** `code_name`, `usable` and `name_trouble` (`piece_names.rs`); `game::names::free` for one not taken; `free_name` (`commands.rs`) for an entity's
- **What's picked, and moving, copying or deleting it:** `Selection` and its functions (`selection.rs`)
- **A key or menu command:** `Command` (`commands.rs`); `KeysOn` for whose the Delete key is
- **Choices of a project's files:** `picture_choices`, `clips_choices`, `sound_choices` and the rest (`loading.rs`); lists by name in `code_cards.rs` (`sound_files`, `level_files`)
- **Dropdowns of pictures, pieces and clips:** `look_card.rs`
- **Choosing another entity:** `pick_from_world` (`entity_picker.rs`)
- **A sound file's shape, a made sound, or one to play:** `Sounds::picture`, `made` and `clip` (`sounds.rs`)
- **Trying a sound on a page:** `Editor::try_sound` (`sounds.rs`)
- **Reading a picture file:** `read_picture` (`library_panel.rs`); writing one, `png_of` (`sheet_drawing.rs`)
- **An effect's preview:** `Preview` (`effect_preview.rs`)
- **Drawing between two ticks:** `Between` (`between.rs`)
- **A size in megabytes, in words:** `megabytes` (`export_beside.rs`)
- **A page's Used by card:** `UsedBy` (`used_by.rs`)
- **Telling the user:** `Editor::say` for the status bar; `Console::add`; a `Problem` for a mistake to fix
- **Points on the grid:** `Snapping` (`snapping.rs`)

## The files

| File | What it's for |
| --- | --- |
| `mod.rs` | `Editor`, what it holds, and a frame of it: which panels and page are drawn. Open it to add a page or a panel. |
| `top_bar.rs` | File, Undo, Redo and the tools, Play over Properties, and the search with the project's and level's names. |
| `status_bar.rs` | What was last said, what's picked and where the game is. |
| `commands.rs` | What a key or menu asks for, the keys that ask it, and doing it: undo, adding, deleting, framing. |
| `opening.rs` | Opening and saving levels, saved entities and projects. |
| `loading.rs` | Pictures, clips, skeletons and tile maps loaded as the level shows them, and lists of them to choose from. |
| `documents.rs` | Several levels open at once, each with its own undo, view and game; switching between them. |
| `doc_tabs.rs` | The tabs over the middle, for levels and pages alike, and what's in front. |
| `unsaved.rs` | Asking before changes are lost, and saving the page in front. |
| `viewport.rs` | The level drawn in the middle: its camera, clicks and what's drawn over it. |
| `ground_card3d.rs` | The Ground card in a 3D level, the brushes that shape, paint and cut it in the view, and its pieces on the graphics card. |
| `area_card3d.rs` | The Area card in a 3D level (water, wind, gravity of its own, a pull, thick air), adding one, and its room drawn in the view. |
| `solid_cards3d.rs` | The Collider, Body and Trace cards of what's in a 3D level. |
| `view3d.rs` | A 3D level's view: flying, going round, picking, its compass, pills and markers, and the game seen through its camera. |
| `shapes3d.rs` | A 3D level's shapes as they're drawn: their triangles on the graphics card, and what each was last drawn as, kept till it changes. |
| `water3d.rs` | Water with waves in a 3D level's view: its surface laid out finely by the eye, as high as the physics has it. |
| `view_pills.rs` | The pills along the view's top: the zoom, Show, and the game's state. |
| `selection.rs` | What's picked, and picking, moving, duplicating and deleting. |
| `transform_tools.rs` | Moving, turning and sizing what's picked with handles in the view. |
| `save_pictures.rs` | Saved games' small pictures: taken from the game's view as it's saved, and shown on the game's screens. |
| `scattering.rs` | The scatter brush: copies dropped along a drag, each a little different. |
| `aligning.rs` | Lining up what's picked, or spreading it evenly. |
| `snapping.rs` | The view's grid and snapping to it. |
| `level_panel.rs` | The Level list: the level's entities as a tree. |
| `properties.rs` | Properties: which cards show for what's picked, and the Transform card. |
| `component_menu.rs` | Properties' top row: what's picked, + Component and + Code. Open it to offer a new part. |
| `look_card.rs` | The Look card, and choosing pictures, pieces and clips. |
| `handles3d.rs` | A 3D level's handles: moving, turning and sizing what's picked, the line down to what's under it, and its tool bar. |
| `held_mouse.rs` | The mouse held by a 3D game whose camera it turns: when the game gets it, and how it's given back. Also how flying in the 3D view keeps the arrow in place. |
| `cards3d.rs` | Properties in a 3D level: Place, Shape, Model, Sky and light, and Camera; and adding new things there. |
| `camera_card.rs` | The Camera and Parallax cards. |
| `block_tool3d.rs` | Drawing a 3D level out of blocks: a floor dragged on anything, pulled up or down, added or cut away; and making a shape a block. |
| `block_card3d.rs` | The Block card in a 3D level: joined to another, taken apart, and saved as a model. |
| `block_pulling3d.rs` | Pulling a block about: its faces, edges and corners picked and dragged, pieces pulled out, smaller faces, cuts across, and what each face is made of. |
| `line_tool3d.rs` | Drawing and bending a line in a 3D level: its points, what pulls them, and the tool's strip. |
| `line_card3d.rs` | The cards of a line in a 3D level: the list of what lies along it, and how each is. |
| `lines3d.rs` | What lies along lines in a 3D level's view: its triangles on the graphics card. |
| `walls3d.rs` | Drawing walls in a 3D level corner by corner, and the card saying how the next ones are. |
| `blocks3d.rs` | Blocks in a 3D level's view: their triangles on the graphics card, each material's apart. |
| `body_card.rs` | The Body card: how an entity falls and is pushed about, and giving it a body with a shape. |
| `collider_card.rs` | The Collider and Zone cards. |
| `part_cards.rs` | The Skeleton, Effect, Text and Projectile cards. |
| `character_card.rs` | The ready-made character's card, and its jump drawn in the view. |
| `character_card3d.rs` | The Character card in a 3D level, what a camera that goes round has on its card, adding a character, and the outline that shows how big it is. |
| `path_cards.rs` | The Path and Follows a path cards. |
| `camera_areas.rs` | The Camera area card, and the areas in the view. |
| `draw_layers.rs` | The project's draw layers, and an entity's Draw order card. |
| `tags.rs` | The project's tags, and an entity's as chips. |
| `area_card.rs` | What a zone does to what's in it: wind, gravity, a pull, thick air, water; and its arrows and waves in the view. |
| `breaks_card.rs` | How an entity breaks, in 2D and 3D: how hard a hit, into how many bits. |
| `bits3d.rs` | Bits of broken things in a 3D level's view: a shape's sides, or a model cut down to its bit, kept on the graphics card. |
| `ends.rs` | A Trace's, a ribbon trail's and a joint's ends, and the point an area pulls to, dragged in the view. |
| `looking_back.rs` | Looking back at the last ten seconds of play while paused, letting bodies settle in the editor, and who meets whom on the Layers page. |
| `material_looks.rs` | The material files on the graphics card: read, their pictures made ready beside the frame, kept while something wears them, and drawn as balls for the Library. |
| `model_animation.rs` | The animation picked on a model's page: its timeline with its feet, moments and what code hears, and its cards in Properties. |
| `model_limbs.rs` | What a model goes limp in, on its page: listed, drawn over it, how far each bends dragged by its points, both sides alike, and letting it all fall. |
| `model_mix.rs` | The mixes of a model's animations on its page: listed, tried on a line or a square under the stage, and their cards. |
| `model_motion.rs` | What moves on a model's page: its bones listed and drawn over it, its animations listed, renamed and cut, and the bar that plays them. |
| `model_page.rs` | A model's own page: on the stage, its pieces on the left, and its size, front, materials and how it's solid in Properties, for every one of it. |
| `model_sways.rs` | A bone picked on a model's page: its cards, whether it sways and how, and the model walking round the stage to see that. |
| `open_files.rs` | What a page of files each open on a tab needs of opening, closing, undo and following a moved file (`OpenFiles`): materials', models' and pages of states. |
| `states_page.rs` | A page of states: its parts and arrows, what it knows and can be asked for, tried on the stage beside them; and all the project's, read for the level. |
| `states_cards.rs` | What Properties shows of an arrow or a state picked on that page. |
| `material_page.rs` | A material's own page: on a ball, a cube or a wall in the middle, with its look, how it's laid and how it feels in Properties. |
| `stage3d.rs` | The stage a page shows a thing in 3D on: looking round it, its floor, and light by day, evening or indoors; a ball drawn on its own for the Library. |
| `materials.rs` | Project settings › Materials, the rows a material is chosen in (`material_row`, in 3D `made_of_row`), what a game's things are made of (`materials_now`), and Problems for one that's gone, or an animation a model hasn't got. |
| `palettes.rs` | The project's palettes: their list, the pop-up that changes one, and the pictures drawn in them. |
| `joint_card.rs` | A joint's card, in 2D and 3D, and 2D's joints drawn in the view with how far they go. |
| `joint_handles3d.rs` | A joint in a 3D level's view: drawn with its arcs and cone, and its ends and limits dragged there. |
| `level_card.rs` | The Level card, while nothing is picked. |
| `entity_picker.rs` | Choosing another entity in a card, from a list or by a click in the view. |
| `code_cards.rs` | Components written in code: their cards, New code and Open code, checking the game's code, and the project's files by name for game code. |
| `live_cards.rs` | Components' values while the game plays. |
| `sound_card.rs` | A sound placed on an entity: its card, its rings in the view, and dropping one into the level. |
| `placed_sounds.rs` | The level's own sounds playing, in the game and with Listen. |
| `trace_card.rs` | A Trace's card, and every Trace drawn in the view with where it stops. |
| `trail_card.rs` | A trail's card, and the line between a ribbon's ends in the view. |
| `trails.rs` | Trails drawn while the game plays: fading copies, and ribbons. |
| `light_card3d.rs` | The Light card in a 3D level, and how far a picked light shines drawn round it. |
| `light_card.rs` | A light's card, and its ring in the view, dragged by its dot. |
| `links_tab.rs` | The Links tab beside Properties: what's linked to what, and what's broken. |
| `collider_shaping.rs` | A collider's points and edges dragged in the view. |
| `zone_points.rs` | Drawing a freeform zone in the view. |
| `zone_shaping.rs` | Changing a freeform zone's shape in the view. |
| `path_points.rs` | Paths drawn and changed in the view. |
| `atlas.rs` | The pop-up that cuts one shape from a sprite's picture. |
| `library_panel.rs` | The Library in the bottom panel: folders and files, dragging, renaming, and following files changed outside. |
| `new_files.rs` | Making new files, and the window that asks their names. |
| `flow_files.rs` | Flows as files: making, opening and renaming one, what's named after it following. |
| `flow_page.rs` | A flow's page: its lists on the left, its nodes in the middle, and everything done to them. |
| `flow_nodes.rs` | A flow's nodes as the graph draws them, what the menu offers, and which slot a line goes to. Open it for how nodes look. |
| `flow_cards.rs` | What a flow's page shows in Properties: a node, a variable, or the flow itself. |
| `flow_watch.rs` | A flow as it runs while the game plays: its lit lines, its state and values, and the node that stopped it. |
| `flow_cas.rs` | A flow shown as Cas, and turned into a code file for good. |
| `strands.rs` | The Strands card, and strands and the water's surface drawn. |
| `templates_joined.rs` | The templates made of bodies joined together: door, seesaw, bridge, chain, cart, lift and axe. |
| `templates.rs` | Ready-made entities to start a new one from. |
| `importing.rs` | Bringing pictures, sounds, fonts and 3D models into the project, a model with the files it needs. |
| `model_files.rs` | The project's 3D models read from their files on threads of their own, put on the graphics card, and given to the level so they can be met; their pictures in the Library. |
| `picture_view.rs` | A picture on its own tab, to see it large. |
| `console.rs` | The Console: what the editor and game code said. |
| `problems.rs` | Mistakes in the level and the project's files, each with its fix. Open it to add a check. |
| `changes_panel.rs` | The Changes tab: keeping or throwing away what was changed while playing. |
| `review.rs` | What was changed by hand while the game runs, kept apart from what the game did. |
| `search.rs` | One search for everything the editor can do. |
| `play.rs` | Play, Pause and Stop, a tick of the game, changing level, and saved games. |
| `particles.rs` | Effects playing in the game. |
| `sounds.rs` | The sound card, sound files read and kept, previews, and the game's sounds worked out ahead and played. |
| `moment_page.rs` | A moment's page: its parts on a timeline, played over the level's own picture. |
| `used_by.rs` | The card on a file's page saying what uses it. |
| `sound_page.rs` | A sound's page: its recordings, what it's made from or its music's marks, and how it plays. |
| `alone.rs` | A game with nothing of the editor round it, as the player opens and draws it. |
| `graphics_page.rs` | Project settings › Graphics, and beside it this computer's graphics and playing the game in its own window. |
| `input_devices_page.rs` | Project settings › Gamepad and Mouse, and the game's rumble as it plays. |
| `pointer.rs` | The game's pointer: the computer's own, a picture or none, and when it hides. |
| `about_page.rs` | Project settings › Identity's who made it, and Logs and reports. |
| `window_page.rs` | Project settings › Window and Starting: the game's own window, its first level, its loading picture and its icon. |
| `between.rs` | Where things were a tick ago, so they can be drawn on their way between two ticks. |
| `export_page.rs` | File › Export…: the list of the project's exports, and the settings page of the one shown. |
| `export_rows.rs` | Every setting of an export, in its parts, and the search over them. Open it to add one. |
| `export_beside.rs` | Beside that page: what's good to know before exporting, and about how big the game will be, worked out on a thread. |
| `export_making.rs` | Making exports one after another on a thread, the certificate's password, and what happens after. |
| `export_done.rs` | What came of an export: what it did, how it drew, what's in its folder. |
| `headless.rs` | The editor with no window: checking and playing a project from the command line. |
| `sound_settings.rs` | Project settings › Sound, and making a ready-to-use options screen. |
| `project_settings.rs` | Project settings: its list of pages and most of them. |
| `input_page.rs` | Project settings › Actions: actions and their keys. |
| `translations.rs` | The game's languages and lines as the editor works on them. |
| `translations_page.rs` | Project settings › Languages, and the Translations page. |
| `steps.rs` | Undo and redo for a file open on a page. |
| `looks_rows.rs` | The Looks card's rows, on a sprite sheet's page and a clips file's. |
| `seasons.rs` | Everything shown in one look at once, such as a season's. |
| `clips_page.rs` | The Animations page: an animations file's list, its frames playing, and its settings. |
| `frame_picker.rs` | Picking an animation's frames from its sheet on that page, each row a direction, cutting a picture not cut yet; and the ring showing an animation every way it faces. |
| `clip_sounds.rs` | What an animation's frames do, on that page: their sounds, their moments, and the frames a trail is on for. |
| `clip_hitboxes.rs` | Hitboxes on an animation's frames, on that page. |
| `screen_looks.rs` | How a whole screen looks: `Brush` draws words, boxes and shapes plain, with a line or a light round them, or on the screen's own pixels. |
| `screen_page.rs` | The Screen page: a screen open on its tab, its undo, its keys and saving, and the window it's shown in. |
| `screen_elements.rs` | The Screen page's Elements, down the left: folding, dragging, adding, copying and taking away parts. |
| `screen_canvas.rs` | The Screen page's middle: picking, moving and resizing parts, and landing in line with others. |
| `screen_card.rs` | The Screen page's Properties: the picked part's settings, or the whole screen's. |
| `screen_view.rs` | The Screen page's part of the bar and its pills: the window to try, the safe area, snapping, what's behind. |
| `screen_pieces.rs` | The bottom panel's Pictures on a screen's page, whose pieces are dragged onto it. |
| `screen_pen.rs` | The Screen page's pen: drawing a shape point by point, and changing the points of one. |
| `screen_tools.rs` | The Screen page's tools: drawing out a panel, an ellipse, a line, words, a picture or a button, pinned to what it's nearest. |
| `screen_values.rs` | Values to try on a screen's page, in place of the game's, and saying which words run into each other. |
| `screen_draw.rs` | Drawing a screen, on its page and over the game: `draw`, and `Frame` for where it goes on a window of any shape. |
| `screen_fonts.rs` | The project's fonts, for screens' words. |
| `conversation_page.rs` | The Conversation page, on the shared graph editor. |
| `skeleton_page.rs` | The Skeleton page: bones, their pictures and clips. |
| `effects_tab.rs` | An effect's page: its emitter's cards and most of their settings. |
| `effect_cards.rs` | The settings of Size over life, Hits the ground, Starts another and Trail. |
| `effect_preview.rs` | An effect's preview: playing, what its particles start, and the pretend ground. |
| `table_page.rs` | A data table's page, like a spreadsheet. |
| `table_things.rs` | What a table's cells can name (rows, animations, tiles, pieces, sounds), with their pictures, and following renames into every table. |
| `stops.rs` | Stopping game code at a line or a mistake: the lines, the tick set aside, going on. |
| `stops_page.rs` | What's shown while stopped: the bar, the cards and the Stops tab. |
| `code_page.rs` | Typing game code in the editor. |
| `copies.rs` | Copies of saved entities: grafted as a level opens, and what each has as its own. |
| `piece_names.rs` | Names code can use, and renaming a picture's pieces everywhere. |
| `cut_picture.rs` | Cutting a picture into pieces: the board a sprite sheet's page is made of. |
| `sheet_page.rs` | A sprite sheet's page: its settings and saving. |
| `sheet_panel.rs` | A sprite sheet's pieces in the bottom panel. |
| `sheet_folders.rs` | A sprite sheet's folders. |
| `sheet_animation.rs` | Making a sprite sheet's animations. |
| `sheet_board.rs` | Where a sheet's picture is on its board: whole, or pulled apart by its `.rip` file. |
| `sheet_checks.rs` | A sprite sheet's checks: stray pixels and overlapping pieces. |
| `sheet_drawing.rs` | Drawing on a sprite sheet's picture: pencil, fill, picking a colour, eraser. |
| `sheet_collision.rs` | A sprite sheet's collision shapes. |
| `tile_map_page.rs` | A tile map's page: its tiles and their settings. |
| `tile_map_sheets.rs` | A tile map's page when it paints with sprite sheets. |
| `tile_files.rs` | Tile map files: giving a level's maps their tiles, and following changes. |
| `tile_paint.rs` | Painting tiles in the view. |
| `paint_drawer.rs` | The tiles to paint with, in the bottom panel. |
| `speed_window.rs` | File › Speed test. |
| `tests.rs` | Tests of the editor as a whole. |

A file ending `_tests.rs` holds the tests of the file it's named after, and isn't listed.
