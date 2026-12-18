# Text, and what is never kept

**Text** is kept where the element keeps text (`text`, `tspan`, `textPath`, `title`, `desc`, `style`, blanks elsewhere) and escaped again, never copied. A CDATA section is kept as escaped text. A `style` element is kept only if its text passes the `style` attribute's rule, and drops any element inside it.

**Never kept:** comments, processing instructions, the XML declaration, a DOCTYPE and anything after the root. With no DOCTYPE no entity is defined and a reference is dropped, which stops external entities and "billion laughs".
