declare global {
  namespace App {
    interface PageState {
      /** Ctrl+K opened this: the page shows what its address names. */
      asked?: boolean;
    }
  }
}

export {};
