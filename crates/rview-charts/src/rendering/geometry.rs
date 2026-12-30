//! Backend-neutral geometry and drawing commands.

/// Two-dimensional point in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

/// Axis-aligned rectangle in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

impl Rect {
    /// Creates a rectangle when all dimensions are finite and non-negative.
    ///
    /// # Parameters
    /// - x, y: Top-left coordinate.
    /// - width, height: Extents in logical pixels.
    ///
    /// # Returns
    /// Some rectangle for finite coordinates and non-negative extents.
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Option<Self> {
        [x, y, width, height]
            .iter()
            .all(|v| v.is_finite())
            .then_some(())?;
        (width >= 0.0 && height >= 0.0).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }

    /// Returns the right edge coordinate.
    #[must_use]
    pub fn right(self) -> f64 {
        self.x + self.width
    }

    /// Returns the bottom edge coordinate.
    #[must_use]
    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    /// Returns whether the point is inside this rectangle, including edges.
    #[must_use]
    pub fn contains(self, point: Point) -> bool {
        point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }
}

/// RGBA color with 8-bit channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
    /// Alpha channel.
    pub a: u8,
}

impl Color {
    /// Creates an opaque RGB color.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

/// Generates horizontal and vertical crosshair guides inside the plot bounds.
///
/// The crosshair is omitted when its position is outside the plot or any
/// coordinate is non-finite. The returned commands are backend-neutral.
///
/// # Parameters
/// - position: Pointer position in plot-local logical pixels.
/// - plot: Plot rectangle used to clip the guides.
/// - color: Guide color.
///
/// # Returns
/// Two line commands when the pointer is inside the plot; otherwise an empty vector.
pub fn render_crosshair(position: Point, plot: Rect, color: Color) -> Vec<DrawCommand> {
    if ![position.x, position.y]
        .iter()
        .all(|value| value.is_finite())
        || !plot.contains(position)
    {
        return Vec::new();
    }
    vec![
        DrawCommand::Line {
            from: Point {
                x: position.x,
                y: plot.y,
            },
            to: Point {
                x: position.x,
                y: plot.bottom(),
            },
            color,
            width: 1.0,
        },
        DrawCommand::Line {
            from: Point {
                x: plot.x,
                y: position.y,
            },
            to: Point {
                x: plot.right(),
                y: position.y,
            },
            color,
            width: 1.0,
        },
    ]
}

/// A primitive drawing operation understood by rendering adapters.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    /// Draw a straight segment with a logical-pixel width.
    Line {
        from: Point,
        to: Point,
        color: Color,
        width: f64,
    },
    /// Fill an axis-aligned rectangle.
    FillRect { rect: Rect, color: Color },
    /// Fill a closed polygon in logical-pixel coordinates.
    FillPolygon { points: Vec<Point>, color: Color },
    /// Stroke an axis-aligned rectangle.
    StrokeRect {
        rect: Rect,
        color: Color,
        width: f64,
    },
}
