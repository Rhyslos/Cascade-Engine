# Tables

> A game's numbers in one place, like a spreadsheet: items, crops, enemies.

## When to use it
When you have many things of a kind, each with the same facts: a name, a price, how many days it grows. Changing them in a table is quicker than looking for them in code.

## How to use it
1. Choose **File › New table…** and name it: `Crops`.
2. On the right, under **Each row is a**, type what one row is: `Crop`.
3. Click **+ Column** for each fact, and choose what it holds: **words**, **whole numbers**, **numbers**, **yes or no**, a **row of a table** (the item a crop gives), an **animation**, a **tile**, a **picture**, a **sound**, a **saved entity** (what a seed grows into) or a **tag**. All after the row are picked from a list, with their pictures: click the cell, and type to find one.
4. Click **+ Row** for each crop. Its **ID** is the name code uses: `Parsnip`.
5. Press `Ctrl + S`.

![A table of crops](pictures/table.png)
The line at the bottom shows how code reads the table.

The arrow keys, `Tab`, copying and pasting work as in a spreadsheet. A click on a heading sorts by it, to look at; the file keeps its own order. **Export CSV** and **Import CSV** take it to a spreadsheet program and back.

**In code,** each row is an option of a state named after what a row is:

```cas
import Crop from "game";

module Plant {
    Crop crop: Crop.Parsnip;
    int age: 0;
    method morning() {
        age +: 1;
        is age >= crop.days? then {
            print("The {crop.name} is ripe: {crop.price} coins");
        }
    }
}
end
```

`crop` is a setting, so Properties offers every crop in the table. `loop (Crop c in Crop) { … }` goes through them all.

## Tips and common problems
- **Problem:** code can't change a price. **Why:** a table is the game's design, and stays as it is while playing. **Fix:** keep what changes in a module.
- **Problem:** a column is called something else in code. **Why:** names there have no spaces. **Fix:** the line at the bottom shows the name.

## Related
- [Data tables in game code](../game-code.md#data-tables)
