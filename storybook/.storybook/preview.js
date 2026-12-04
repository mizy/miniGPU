import "./preview.css";

/** @type {import('@storybook/html-vite').Preview} */
export default {
  parameters: {
    // A whole-window canvas is the point, so no padding and no centered column.
    layout: "fullscreen",
    controls: { expanded: true, sort: "requiredFirst" },
    options: {
      storySort: {
        order: [
          "Basics",
          "Camera",
          "Materials",
          "Geometry",
          "Sprites",
          "Loading",
          "Compute",
        ],
      },
    },
  },
};
