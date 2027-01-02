"""A place on the page."""


class Bbox(tuple):
    """A place on the page, as parts of it: left, bottom, right and top."""

    x0, y0, x1, y1 = (property(lambda self, i=i: self[i]) for i in range(4))
    width = property(lambda self: self[2] - self[0])
    height = property(lambda self: self[3] - self[1])
    bounds = property(lambda self: (self[0], self[1], self.width, self.height))
