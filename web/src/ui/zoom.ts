/** How much larger than usual the page is drawn. Distances measured on the screen are divided by it to be written in a style. */
export const zoom = (): number => document.documentElement.currentCSSZoom ?? 1;
