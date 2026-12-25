// ESLint flat config for the VOLAR extension (T500).
import tseslint from "typescript-eslint";

export default tseslint.config(
  { ignores: ["out/**", "node_modules/**", ".vscode-test/**"] },
  ...tseslint.configs.strict,
  {
    rules: {
      eqeqeq: "error",
      curly: "error",
      "no-console": "error",
    },
  },
  // The pages' scripts are not type-checked: a name declared twice stops the whole page.
  { files: ["media/**"], rules: { "no-redeclare": "error" } },
);
