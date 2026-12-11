# The page animates the launcher's size, in a window with room for every size

Opening Settings grows the launcher and closing it shrinks it back. The Shell used to resize the window itself every 8 ms, but WebView2 draws the page a frame or more behind its window, so the edges and the content never moved together. With a Solid Theme, where the page draws the launcher's outline and the rest of the window is see-through (ADR-0011), the window now always has room for every size the launcher takes. The Shell tells the page where to draw the launcher (`Frame`), and the page moves and resizes it with a CSS transition, so outline and content are always drawn together. `SetWindowRgn` cuts the window down to the launcher when nothing is moving, so clicks beside it go to whatever is behind.

## Considered Options

- **Resizing the window in step with the display:** still a frame behind the page, whatever the timing.
- **Making the window roomy only while it moves:** its top left corner would have to move, and the page's old picture would be seen in the wrong place until it is drawn again.

## Consequences

- Windows draws an old-style frame, title bar included, on a window cut to a shape, and it showed for one frame whenever the cut was lifted. `draw_no_frame` drops the messages that draw it.
- Mica and Acrylic fill the whole window, so with those Themes the Shell still resizes the window step by step.
- For about half a second after a change of size the cut is lifted, and clicks in the see-through part are lost.
- Anything else that changes the launcher's size has to add its `Shape` to the ones the window makes room for.
