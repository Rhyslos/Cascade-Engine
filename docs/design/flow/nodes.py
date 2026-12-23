"""Every Cascade Flow node, once. The sheet, and later the editor's menu, are made from this list.

A slot is "name:type=box". Types: i whole number, f number, b true or false, c choice, e entity, w words,
p place, k colour, x whatever is joined; [] after the type is a list; ! has no box, a line has to be joined.
N(name, icon, what it does, ins, outs, call, more=settings only in Properties, arrows "io" (in, out), ways=named ways out)
"""
def N(name, icon, say, ins='', outs='', call='', more='', arrows='io', ways='', twin=''):
    return dict(name=name, icon=icon, say=say, ins=[s for s in ins.split('; ') if s], outs=[s for s in outs.split('; ') if s],
                call=[c for c in call.split() if c], more=more, arrows=arrows, ways=[w for w in ways.split('; ') if w], twin=twin)
WHO='Who:e=Itself'; MAP='Map:e=The first one'
def S(name, icon, say, slot, call, who=True, twin=None):
    "A Set node: gives one of the entity's own values a new one. Its twin is the grey node that only reads it."
    return N('Set '+name, icon, say, (WHO+'; ' if who else '')+slot, '', call, twin=twin or name)
o=dict(arrows='o'); v=dict(arrows='')

SECTIONS=[
('starts','Starts it','Where a line begins. Nothing leads into these.',[
 ('The basics',[
  N('Begin play','play','Runs once, as the game starts or the entity is made.',**o),
  N('Input','key','Runs when the player uses one of the game\'s actions.','Action:c=Use; When:c=Pressed',call='Input.isPressed Input.isHeld Input.isReleased',**o),
  N('Update','upd','Runs again and again for as long as the game does.','','delta:f',**o),
  N('Every','time','Runs again and again, with some seconds between.','Seconds:f=2',**o),
 ]),
 ('Zones',[
  N('Entered','zone','Something came into its zone.','Only:c=Anyone','who:e','Entity.Entered','How often, Zone; gives where, side, inside, zone',**o),
  N('Exited','zone','Something went out of its zone.','Only:c=Anyone','who:e','Entity.Exited','How often, Zone; gives where, side, inside, zone',**o),
  N('Went into a zone','zone','It came into someone else\'s zone.','Only:c=Any zone','zone:e','Entity.EnteredZone',**o),
  N('Left a zone','zone','It went out of someone else\'s zone.','Only:c=Any zone','zone:e','Entity.LeftZone',**o),
 ]),
 ('Fighting',[
  N('Struck','hit','One of its hitboxes struck something.','Only:c=Anyone','who:e; hitbox:c','Entity.Struck',**o),
  N('Struck by','hit','Someone else\'s hitbox struck it.','Only:c=Anyone','who:e; hitbox:c','Entity.StruckBy',**o),
  N('Projectile hit','hit','It\'s a projectile, and it hit something.','Only:c=Anyone','who:e','Entity.Hit',**o),
  N('Hit by projectile','hit','A projectile hit it.','','projectile:e','Entity.HitBy',**o),
 ]),
 ('Moving',[
  N('Landed','land','It came down onto the ground.',call='Entity.Landed',**o),
  N('Hit a wall','wall','It started touching a wall.',call='Entity.HitWall',**o),
  N('Jumped','jump','Its ready-made character jumped.',call='Entity.Jumped',**o),
  N('Arrived','flag','It got to where Walk to sent it.',call='Entity.Arrived',**o),
  N('Path ended','path','It came to the end of its path.',call='Entity.PathEnded',**o),
 ]),
 ('The mouse',[
  N('Clicked','click','It was clicked.',call='Entity.Clicked',**o),
  N('Mouse on','click','The mouse came onto it.',call='Entity.PointerEntered',**o),
  N('Mouse off','click','The mouse went off it.',call='Entity.PointerLeft',**o),
  N('Drag started','click','The player started dragging it.',call='Entity.DragStarted',**o),
  N('Drag ended','click','The player let go of it.',call='Entity.DragEnded',**o),
 ]),
 ('Clips and the camera',[
  N('Clip ended','clip','A clip played once came to its end.','Only:c=Any clip','clip:c','Entity.ClipEnded',**o),
  N('Frame event','clip','A frame with an event on it came to show.','Only:c=Any event','event:c','Entity.Frame',**o),
  N('New camera area','cam','The camera came into another area.','','area:e','Entity.CameraAreaChanged',**o),
 ]),
 ('Screens and talking',[
  N('Button pressed','screen','A button on a screen was pressed.','Button:c=Picked','item:i; words:w','event.MorningPicked',**o),
  N('Typing finished','screen','A text has typed all its words out.','','part:c','event.TypingFinished',**o),
  N('Talk started','talk','A conversation started.','','talk:c','event.DialogueStarted',**o),
  N('Line shown','talk','Someone said a line.','','speaker:c; words:w','event.LineShown',**o),
  N('Choices shown','talk','The player has choices to pick from.',call='event.ChoicesShown',**o),
  N('Talk ended','talk','A conversation ended.','','talk:c','event.DialogueEnded',**o),
 ]),
 ('Your own events, and the end',[
  N('Opened','bell','Hears one of your own events. Named after the event.','From:e=Gate',**o),
  N('Send Opened','send','Tells everyone who listens that it happened.'),
  N('End','stop','The end of the line. You can leave it out, except to give answers back.',arrows='i'),
 ]),
]),
('chooses','Chooses the way','Steers where the white line goes, and when.',[
 ('Asking',[
  N('When','ask','One way if it\'s true, another if it\'s false.','Value:b=alive',arrows='i',ways='true; false'),
  N('Is','ask','Compares two things.','First:i=damage; < less than:i=5',more='+ or is, for more questions',arrows='i',ways='then; or'),
  N('Check','ask','One way out for each choice there is.','Value:c=tool',arrows='i',ways='Hoe; Seeds; Can'),
 ]),
 ('Repeating',[
  N('For each','loop','Goes through a list, one thing at a time.','List:e[]!','slime:e; count:i',arrows='i',ways='each; after'),
  N('Repeat','loop','Does it a number of times.','Times:i=5','count:i',arrows='i',ways='each; after'),
  N('Stop repeating','loop','Leaves the For each or Repeat it\'s in.',arrows='i'),
 ]),
 ('Waiting',[
  N('Wait','time','Pauses this line. The game carries on.','Seconds:f=1',more='If it starts again'),
  N('Wait until','time','Pauses until something is true.','True:b=alive; Or after:f=never'),
  N('Cooldown','cool','Not again so soon.','Seconds:f=0.5',arrows='i',ways='ready; not yet'),
 ]),
]),
('states','States','A line in changes to it.',[
 ('',[ N('Angry','state','Named after the state. Lights up while it\'s the one.',arrows='i',ways='begins; during; ends') ]),
]),
('entities','Entities','Moves, makes, changes and removes things in the level.',[
 ('Making and removing',[
  N('Make a copy','ent','Makes a saved entity at a place.','Of:c=Coin; Where:p=Its place','copy:e','World.make'),
  N('Remove','ent','Takes it out of the game, with its children.',WHO,call='Entity.remove'),
 ]),
 ('Moving',[
  N('Move','move','Moves it, stopping at walls.',WHO+'; Direction:p!; Speed:f=3',call='Entity.move'),
  N('Walk to','flag','Walks there, round what\'s in the way.',WHO+'; Where:p!','found a way:b','Entity.walkTo','Speed'),
  N('Stop walking','flag','Stops it where it is.',WHO,call='Entity.stopWalking'),
  N('Push','push','Pushes its character, as a hit knocks it back.',WHO+'; Speed:p=0, 0',call='Entity.push'),
  N('Drop down','land','Falls through the platform it stands on.',WHO,call='Entity.dropDown'),
  S('character on','jump','Turns its ready-made character on or off.','To:b=True','Entity.characterOn'),
 ]),
 ('Its place and shape',[
  S('position','ent','Puts it somewhere at once.','To:p=0, 0','Entity.position'),
  S('turn','ent','How far it\'s turned, in degrees.','To:f=0','Entity.turn'),
  S('size','ent','How big it is. 1 is as made.','To:f=1','Entity.size'),
  S('mirrored','ent','Whether it\'s flipped left to right.','To:b=True','Entity.mirrored'),
  S('parent','ent','Whose child it is.','To:e=Nothing','Entity.parent'),
 ]),
 ('Paths',[
  N('Follow path','path','Gives it a path to go along.',WHO+'; Path:e!',call='Entity.follow'),
  S('path paused','path','Stops it on its path, or lets it go on.','To:b=True','Entity.pathPaused'),
  S('path speed','path','How fast it goes along its path.','To:f=2','Entity.pathSpeed'),
  S('path place','path','How far along it is, 0 to 1.','To:f=0','Entity.pathAt'),
 ]),
 ('Tags and colliders',[
  N('Add tag','tag','Gives it a tag.',WHO+'; Tag:c=Player',call='Entity.addTag'),
  N('Remove tag','tag','Takes a tag off it.',WHO+'; Tag:c=Player',call='Entity.removeTag'),
  S('collider size','col','How big its collider is.','To:p=1, 1','Entity.colliderSize'),
  S('collider offset','col','Where its collider is from its place.','To:p=0, 0.5','Entity.colliderOffset'),
  S('layers','col','The layers its collider is on.','To:i[]=Ground','Entity.layers'),
  S('hits layers','col','The layers its projectile hits.','To:i[]=Enemies','Entity.hitsLayers'),
  S('keeps running','time','Goes on while the game is held still.','To:b=True','Entity.keepsRunning'),
 ]),
]),
('see','What you see','Looks, light, effects, the camera, screens and talking.',[
 ('Clips and looks',[
  S('clip','clip','The clip it plays.','To:c=Walk','Entity.clip'),
  S('clips file','clip','Swaps all its clips at once.','To:c=Farmer','Entity.clips'),
  S('look','see','The look it\'s shown in.','To:c=Winter','Entity.look'),
  S('facing','see','The way it faces.','To:c=Right','Entity.facing'),
  S('piece','see','The piece of its picture it shows.','To:c=Ore','Entity.piece'),
  S('visible','see','Shows or hides it.','To:b=True','Entity.visible'),
  S('stretch','see','Squashes or stretches it.','To:p=1, 1','Entity.stretch'),
 ]),
 ('Colours',[
  S('tint','see','Colours or darkens it.','To:k=White','Entity.tint'),
  S('flash','see','Lays a colour over it, as when it\'s hurt.','To:k=White','Entity.flash'),
  S('palette','see','Swaps its colours for a palette\'s.','To:c=Frost','Entity.palette'),
 ]),
 ('In front and behind',[
  S('draw layer','lay','The draw layer it\'s on.','To:c=Default','Entity.drawLayer'),
  S('draw order','lay','Higher is in front.','To:i=0','Entity.drawOrder'),
  S('sort point','lay','Where it\'s sorted from, up or down.','To:f=0','Entity.sortPoint'),
 ]),
 ('Light and effects',[
  N('Play effect','fx','Plays an effect once.','Effect:c=Splash; Where:p=Its place',call='Effects.play'),
  S('effect on','fx','Turns its own effect on or off.','To:b=True','Entity.effectOn'),
  S('light on','sun','Lights or puts out its light.','To:b=True','Entity.lightOn'),
  S('light reach','sun','How far its light reaches.','To:f=5','Entity.lightReach'),
  S('light colour','sun','Its light\'s colour.','To:k=White','Entity.lightColour'),
  S('light of day','sun','Tints the whole game: morning, night.','To:k=White','World.setLight World.light',who=False),
  S('season','see','Shows everything in a look by this name.','To:c=Winter','World.setLook World.look',who=False),
 ]),
 ('Words in the world, and the camera',[
  S('text','txt','The words it shows.','To:w=Hello','Entity.text'),
  S('text size','txt','How big its words are.','To:f=10','Entity.textSize'),
  S('text colour','txt','Its words\' colour.','To:k=White','Entity.textColour'),
  N('Shake camera','cam','Shakes, then dies away.','Strength:f=0.2; Seconds:f=0.3',call='Camera.shake',more='Camera'),
 ]),
 ('Bones',[
  S('bone clip','bone','The skeleton\'s clip it plays.','To:c=Run','Entity.boneClip'),
  N('Turn bone','bone','Turns one bone.',WHO+'; Bone:c=Arm; Degrees:f=0',call='Entity.turnBone'),
  N('Aim bone','bone','Points a bone at a place.',WHO+'; Bone:c=Arm; At:p!',call='Entity.aimBone'),
  N('Release bone','bone','Hands the bone back to its clip.',WHO+'; Bone:c=Arm',call='Entity.releaseBone'),
  N('Set bone piece','bone','Changes the picture a bone shows.',WHO+'; Bone:c=Arm; To:c=Sword',call='Entity.setBonePiece'),
 ]),
 ('Screens',[
  N('Show screen','screen','Shows a screen over the game.','Screen:c=Hud',call='Screens.show'),
  N('Hide screen','screen','Hides it.','Screen:c=Hud',call='Screens.hide'),
  N('Set screen text','screen','Changes a text\'s words.','Part:c=Clock; To:w=Day 1',call='Screens.setText'),
  N('Set bar','screen','How full a bar is.','Part:c=Health; Value:f=3; Out of:f=5',call='Screens.setBar'),
  N('Show part','screen','Shows one part of a screen.','Part:c=Note',call='Screens.showPart'),
  N('Hide part','screen','Hides one part of a screen.','Part:c=Note',call='Screens.hidePart'),
  N('Set list items','screen','Fills a list on a screen.','Part:c=Bag; Items:w[]!',call='Screens.setItems'),
  N('Set part\'s look','screen','Moves, fades or scales a part.','Part:c=Box; Move:p=0, 0; Fade:f=1; Scale:f=1',call='Screens.look ScreenLook.offset ScreenLook.fade ScreenLook.scale'),
  N('Finish typing','screen','Shows the rest of the words at once.','Part:c=Note',call='Screens.finishTyping'),
  N('Set save picture','screen','Shows a saved game\'s picture.','Part:c=Picture; Save:w=Day 1',call='Screens.setSavePicture'),
  N('Set save pictures','screen','Shows a picture for each save in a list.','Part:c=Picture; Saves:w[]!',call='Screens.setSavePictures'),
 ]),
 ('Talking',[
  N('Start talk','talk','Starts a conversation.','Talk:c=Mira',call='Dialogue.start'),
  N('Next line','talk','Moves on to the next line.',call='Dialogue.next'),
  N('Pick choice','talk','Takes one of the choices shown.','Number:i=1',call='Dialogue.choose'),
  N('End talk','talk','Ends the conversation.',call='Dialogue.close'),
  N('Use talk box','talk','Whether the engine\'s own box shows it.','To:b=True',call='Dialogue.useBox'),
  S('language','talk','The language the game is shown in.','To:c=En','Language.use Language.current',who=False),
  S('text speed','talk','How fast words type out.','To:f=1','Settings.setTextSpeed Settings.textSpeed',who=False),
 ]),
]),
('world','The world','Tiles, levels, saving, and the game as a whole.',[
 ('Tiles',[
  N('Set tile','tiles','Paints one cell, or empties it.',MAP+'; Cell:p!; Tile:c=Soil',call='Entity.setTile'),
  N('Fill tiles','tiles','Paints from one corner to the other.',MAP+'; From:p!; To:p!; Tile:c=Soil',call='Entity.fillTiles'),
  N('Set cell value','tiles','Remembers something about a cell.',MAP+'; Cell:p!; Value:c=Watered; To:b=True',call='Entity.setCellFlag Entity.setCellNumber Entity.setCellWord'),
 ]),
 ('Levels',[
  N('Go to level','door','Leaves for another level, started afresh.','Level:c=Mine',call='World.changeLevel'),
  N('Visit level','door','Goes there, and keeps this one to come back to.',WHO+'; Level:c=Shop',call='World.visit',more='Arrive at, Start over'),
 ]),
 ('Saving, and holding still',[
  N('Save game','save','Saves under a name.','Name:w=Day 1',call='World.saveGame'),
  N('Load game','save','Loads the game saved under a name.','Name:w=Day 1',call='World.loadGame'),
  N('Delete save','save','Deletes a saved game.','Name:w=Day 1',call='World.deleteSave'),
  N('Hold game','pause','Holds the game still, for a reason.','Why:w=menu',call='World.hold'),
  N('Let game go on','pause','Lets go of that hold.','Why:w=menu',call='World.release'),
  N('Quit game','stop','Closes the game.',arrows='i'),
 ]),
]),
('sound','Sound','Sounds and music.',[
 ('',[
  N('Play sound','sound','Plays a sound once.','Sound:c=Dig',call='Sound.play Sound.playAt',more='Volume, Where'),
  N('Play music','sound','Loops it as the game\'s music.','Music:c=FarmTune',call='Sound.playMusic',more='Volume, Fade'),
  N('Stop music','sound','Fades the music out.',call='Sound.stopMusic',more='Fade'),
  N('Set music volume','sound','How loud the music is.','To:f=1',call='Sound.setMusicVolume'),
  S('volume','sound','How loud the whole game is, 0 to 1.','To:f=1','Settings.setVolume Settings.volume',who=False),
 ]),
]),
('values','Variables and values','Grey only gives a value, or changes a variable of your own.',[
 ('Your own',[
  N('damage','','A variable: gives what it is now.','','=:i',**v),
  N('Set damage','','Gives a variable a new value.','+: add:i=1'),
  N('Farmer','','Another module\'s variables. Dragged in from the Library.','Who:e=The first one','seeds:i; gold:i; metMira:b',**v),
  N('Timetable','','A row of a data table, with its columns.','Row:c=Mira7','who:w; hour:i; place:w','table',**v),
  N('state','','The state it\'s in.','','=:c',**v),
  N('Time in state','','Seconds since it became this state.','','=:f',**v),
  N('Print','','Writes words in the Console, to check something.','Words:w=Hello'),
 ]),
 ('About an entity',[
  N('On the ground','','Whether it stands on something.',WHO,'=:b','Entity.isOnGround',**v),
  N('At a wall','','Whether a wall stopped its last move.',WHO,'=:b','Entity.hitWall',**v),
  N('At a ceiling','','Whether a ceiling stopped its last move.',WHO,'=:b','Entity.hitCeiling',**v),
  N('Is walking','','Whether it\'s on its way somewhere.',WHO,'=:b','Entity.isWalking',**v),
  N('Has tag','','Whether someone has a tag.',WHO+'; Tag:c=Player','=:b','Entity.hasTag',**v),
  N('Has module','','Whether someone has a module on them.',WHO+'; Module:c=Farmer','=:b','Entity.has Entity.get',**v),
  N('Children','','The entities it holds.',WHO,'=:e[]','Entity.children',**v),
  N('Inside','','What\'s in its zone now.',WHO,'=:e[]','Entity.inside',**v),
  N('Path length','','How long its path is.',WHO,'=:f','Entity.pathLength',**v),
  N('Bone turn','','How far a bone is turned.',WHO+'; Bone:c=Arm','=:f','Entity.boneTurn',**v),
  N('Bone start','','Where a bone starts.',WHO+'; Bone:c=Arm','=:p','Entity.boneAt',**v),
  N('Bone end','','Where a bone ends: a sword\'s tip.',WHO+'; Bone:c=Arm','=:p','Entity.boneEnd',**v),
  N('Bone piece','','The picture a bone shows.',WHO+'; Bone:c=Arm','=:c','Entity.bonePiece',**v),
 ]),
 ('Finding things',[
  N('All with','','Everyone with a module on them.','Module:c=Slime','=:e[]','World.having',**v),
  N('All tagged','','Everyone with a tag.','Tag:c=Rocks','=:e[]','World.tagged',**v),
  N('All near','','Those with a tag near a place, nearest first.','Tag:c=Rocks; Where:p=Its place; Within:f=3','=:e[]','World.within',**v),
  N('Nearest','','The nearest one with a tag.','Tag:c=Player; Where:p=Its place','=:e','World.nearest',**v),
  N('What blocks','','What\'s solid at a place.','Where:p!','=:c','Colliders.at',**v),
  N('Line trace','','The first thing a straight line meets.','From:p=Its place; To:p!','hit:b; who:e; where:p; faces:p; distance:f','Entity.lineTrace Colliders.lineTrace Hit.point Hit.normal Hit.distance','Layers, One-way, No end',**v),
 ]),
 ('Tiles',[
  N('Tile at','','The tile a cell shows.',MAP+'; Cell:p!','=:c','Entity.tileAt',**v),
  N('Cell at','','The cell a place is in.',MAP+'; Where:p=Its place','=:p','Entity.cellAt',**v),
  N('Middle of cell','','Where the middle of a cell is.',MAP+'; Cell:p!','=:p','Entity.cellMiddle',**v),
  N('Cell value','','What a cell remembers.',MAP+'; Cell:p!; Value:c=Watered','=:b','Entity.cellFlag Entity.cellNumber Entity.cellWord',**v),
  N('Tile has tag','','Whether the tile there has a tag.',MAP+'; Cell:p!; Tag:c=Farmable','=:b','Entity.tileHasTag',**v),
  N('Painted cells','','Every cell with a tile.',MAP,'=:p[]','Entity.paintedCells',**v),
  N('Cell size','','How big a cell is.',MAP,'=:p','Entity.cellSize',**v),
 ]),
 ('The player',[
  N('Direction','','Which way the player pushes.','Action:c=Move','=:p','Input.axis Input.vector','From four actions',**v),
  N('Is pressing','','Whether an action is used right now.','Action:c=Use; When:c=Held','=:b','Input.isPressed Input.isHeld Input.isReleased',**v),
  N('Mouse place','','Where the mouse points in the level.','','=:p','Input.pointer',**v),
 ]),
 ('The game, screens and talking',[
  N('Is held still','','Whether anything holds the game.','','=:b','World.isHeld',**v),
  N('Has save','','Whether there\'s a save by this name.','Name:w=Day 1','=:b','World.hasSave',**v),
  N('Saved games','','The names of all saves, latest first.','','=:w[]','World.savedGames',**v),
  N('Saved on','','When it was saved.','Name:w=Day 1','=:w','World.savedOn',**v),
  N('Is shown','','Whether a screen is shown.','Screen:c=Hud','=:b','Screens.isShown',**v),
  N('Is typing','','Whether a text is still typing.','Part:c=Note','=:b','Screens.isTyping',**v),
  N('Is talking','','Whether a conversation is running.','','=:b','Dialogue.isRunning',**v),
  N('The talk','','What\'s being said now, and by whom.','','talk:c; speaker:c; words:w; choices:w[]','Dialogue.current Dialogue.speaker Dialogue.words Dialogue.options',**v),
  N('Can pick','','Whether a choice shown can be taken.','Number:i=1','=:b','Dialogue.isOpen',**v),
  N('Translated line','','A line in the player\'s language.','Line:c=Welcome','=:w','Language.text','A slot for each {name} in it',**v),
 ]),
]),
('ops','Maths, words and lists','Grey too: they work something out from other values.',[
 ('Signs',[N(n,s,y,('a:x=0; b:x=0' if t=='n' else 'a:b!; b:b!' if t=='b' else 'a:b!'),'=:'+('x' if q=='x' else 'b'),**v) for n,s,y,t,q in [
  ('Add','+','','n','x'),('Take away','-','','n','x'),('Multiply','*','','n','x'),('Divide','/','','n','x'),('Remainder','%','','n','x'),
  ('The same as','==','','n','b'),('Not the same as','!=','','n','b'),('Less than','<','','n','b'),('More than','>','','n','b'),('At most','<=','','n','b'),('At least','>=','','n','b'),
  ('And','&&','','b','b'),('Or','||','','b','b'),('Not','not','','1','b')]]),
 ('More maths',[
  N('Round','','To a whole number.','Number:f=3.6; How:c=Nearest','=:i',**v),
  N('Smallest','','The smaller of the two.','a:x=0; b:x=0','=:x',**v),
  N('Largest','','The larger of the two.','a:x=0; b:x=0','=:x',**v),
  N('Keep between','','Never below one, never above the other.','Number:x=0; Low:x=0; High:x=10','=:x',**v),
  N('Without sign','','-3 becomes 3.','Number:x=0','=:x',**v),
  N('Part of the way','','Between two values: 0.5 is halfway.','From:x=0; To:x=1; How far:f=0.5','=:x',**v),
  N('Snap','','To the nearest step, for grids.','Number:x=0; Step:f=1','=:x',**v),
  N('Either','','One of two values, by a question.','Question:b!; True:x=0; False:x=0','=:x',**v),
 ]),
 ('Places',[
  N('Make a place','','From across and up.','x:f=0; y:f=0','=:p',**v),
  N('Split a place','','Into across and up.','Place:p!','x:f; y:f',**v),
  N('Toward','','The way from it to someone.',WHO+'; To:e!','=:p',**v),
  N('Distance','','How far apart two places are.','From:p=Its place; To:p!','=:f',**v),
 ]),
 ('Chance',[
  N('Random whole number','','Like a dice.','From:i=1; To:i=6','=:i',**v),
  N('Random number','','Anything between.','From:f=0; To:f=1','=:f',**v),
  N('Chance','','True this often, in percent.','Percent:f=25','=:b',**v),
  N('Random pick','','One thing from a list.','List:x[]!','=:x',**v),
  N('Random direction','','Any way at all.','','=:p',**v),
 ]),
 ('Words and lists',[
  N('Write words','','Each {name} in it gets a slot.','Words:w={who}: {gold}; who:x!; gold:x!','=:w',**v),
  N('How many','','How many things are in a list.','List:x[]!','=:i',**v),
  N('Is in list','','Whether it\'s in there.','List:x[]!; Thing:x!','=:b',**v),
  N('From list','','One thing in a list, by its number.','List:x[]!; Number:i=0','=:x',**v),
  N('Add to list','','Puts it at the end.','List:x[]!; Thing:x!'),
  N('Take from list','','Takes the first one like it out.','List:x[]!; Thing:x!'),
  N('Empty list','','Takes everything out.','List:x[]!'),
 ]),
]),
('own','Your own nodes','Made by you, once, and used anywhere.',[
 ('',[ N('Splash','own','Named by you. Takes in what you choose.','where:p=Its place; loud:f=1') ]),
]),
]
# Who and Map wait in Properties, and come onto the node when they're needed: ticked there, set to someone
# else, or an entity's line dropped on the node. Only these have Who from the start.
KEEP={'Has tag','Has module'}
for _,_,_,groups in SECTIONS:
    for _,ns in groups:
        for n in ns:
            n['who']=''
            for full,short in((WHO,'Who'),(MAP,'Map')):
                if full in n['ins'] and n['name'] not in KEEP: n['ins'].remove(full); n['who']=short
LEFT={
 'Entity.all':'All the modules of one kind on a single entity. Very rare; code can do it.',
 'Dialogue.when':'The editor\'s own. The engine says game code never needs it.',
 'Dialogue.does':'The editor\'s own. The engine says game code never needs it.',
}
