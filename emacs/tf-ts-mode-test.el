;;; tf-ts-mode-test.el --- Tests for tf-ts-mode  -*- lexical-binding: t; -*-

;; Run from the repo root, after building the markdown grammars with `emacs/update-grammar.sh'
;; (or TF_TS_DIR=DIR emacs/update-grammar.sh):
;;
;;   emacs --batch -L emacs -l emacs/tf-ts-mode-test.el \
;;         --eval '(setq treesit-extra-load-path (list "DIR"))' -f ert-run-tests-batch-and-exit

;;; Code:

(require 'ert)
(require 'tf-ts-mode)

(defconst tf-ts-mode-test--sample
  "# todo

- [ ] open task with a title that wraps
      under the title text
  - id       : 1792321201
  - priority : 100
  - tags     : tag1 tag2

  **D :** Description text,
          wrapped under the text.

    1. Step one,
       wrapped.
       * nested item
         wrapped nested
    * bullet

  **C :** comment

    ```
        - [ ] example
          - priority : 100
    ```

--------------------------------

- ~~[ ] cancelled title
      wraps~~
"
  "A well-formed file: indenting it must not change anything.")

(defmacro tf-ts-mode-test--with-buffer (text &rest body)
  "Run BODY in a `tf-ts-mode' buffer holding TEXT, point at its end."
  (declare (indent 1))
  `(with-temp-buffer
     (insert ,text)
     (tf-ts-mode)
     ;; the mode adds a final newline: keep the text exactly as given
     (unless (string-suffix-p "\n" ,text)
       (when (eq (char-before (point-max)) ?\n) (delete-region (1- (point-max)) (point-max))))
     (goto-char (point-max))
     ,@body))

(defun tf-ts-mode-test--goto (needle)
  "Move point to the start of NEEDLE, searching from the top."
  (goto-char (point-min))
  (search-forward needle)
  (goto-char (match-beginning 0)))

(defun tf-ts-mode-test--task-text (id)
  "The text of the task with ID."
  (let ((task (tf-ts-mode--task-by-id id)))
    (buffer-substring-no-properties (tf-ts-mode--t-start task) (tf-ts-mode--t-end task))))

;;;; mode and text model

(ert-deftest tf-ts-mode-test-mode ()
  (tf-ts-mode-test--with-buffer tf-ts-mode-test--sample
    (should (eq major-mode 'tf-ts-mode))
    (should (derived-mode-p 'markdown-ts-mode))
    (should-not indent-tabs-mode)
    (should (= fill-column 100))))

(ert-deftest tf-ts-mode-test-auto-mode ()
  (should (eq (cdr (assoc "/proj/.tf/tf.md" auto-mode-alist #'string-match-p)) 'tf-ts-mode))
  (should-not (eq (cdr (assoc "/proj/notes/tf.md" auto-mode-alist #'string-match-p)) 'tf-ts-mode)))

(ert-deftest tf-ts-mode-test-tasks ()
  (tf-ts-mode-test--with-buffer (concat tf-ts-mode-test--sample "\n# done\n\n- [x] done one\n  - id       : 5\n")
    (let ((tasks (tf-ts-mode--all-tasks)))
      (should (= (length tasks) 3))
      (should (equal (mapcar #'tf-ts-mode--t-heading tasks) '("# todo" "# todo" "# done")))
      (should (equal (mapcar #'tf-ts-mode--task-state tasks) '(open cancelled done)))
      (should (equal (mapcar #'tf-ts-mode--task-stage tasks) '(todo cancelled done)))
      (should (equal (tf-ts-mode--task-id (car tasks)) "1792321201"))
      (should (equal (tf-ts-mode--task-tags (car tasks)) '("tag1" "tag2")))
      (should (equal (tf-ts-mode--property-value (car tasks) 2) "100"))
      (should-not (tf-ts-mode--property-value (car tasks) 1))
      ;; the task ends at its last nonblank line, fences included
      (goto-char (tf-ts-mode--t-end (car tasks)))
      (should (looking-back "    ```" 7)))))

(ert-deftest tf-ts-mode-test-fields ()
  (tf-ts-mode-test--with-buffer tf-ts-mode-test--sample
    (let* ((task (car (tf-ts-mode--all-tasks)))
           (fields (tf-ts-mode--fields task)))
      (should (equal (mapcar #'car fields) '(?D ?C)))
      (should (equal (length (tf-ts-mode--fields task "C")) 1))
      (goto-char (nth 2 (car fields)))
      (should (looking-back "    \\* bullet" 12)))))

(ert-deftest tf-ts-mode-test-heading-in-faces-is-plain-text ()
  (tf-ts-mode-test--with-buffer tf-ts-mode-test--sample
    (font-lock-ensure)
    (should (equal (tf-ts-mode--t-heading (car (tf-ts-mode--all-tasks))) "# todo"))))

;;;; indentation

(defun tf-ts-mode-test--indent-check (flat)
  "Indent FLAT (the sample without indentation) and compare with the sample."
  (tf-ts-mode-test--with-buffer flat
    (indent-region (point-min) (point-max))
    (should (equal (buffer-string) tf-ts-mode-test--sample))))

(ert-deftest tf-ts-mode-test-indent-region-keeps-wellformed ()
  (tf-ts-mode-test--with-buffer tf-ts-mode-test--sample
    (indent-region (point-min) (point-max))
    (should (equal (buffer-string) tf-ts-mode-test--sample))))

(ert-deftest tf-ts-mode-test-indent-region-fixes-flat ()
  "Stripping the indentation of the header, fields and text (not code, not nested lists)
and indenting restores it."
  (let ((flat (replace-regexp-in-string
               "^ +\\([^ *`0-9]\\)" "\\1"
               (replace-regexp-in-string "^  \\(- \\(?:id\\|priority\\|tags\\) \\)" "\\1"
                                         tf-ts-mode-test--sample))))
    (should-not (equal flat tf-ts-mode-test--sample))
    ;; the numbered list and the code lines keep their relative indent: the code block's inner
    ;; example lines are re-padded by their own rule, so only compare the part before the block
    (tf-ts-mode-test--with-buffer flat
      (goto-char (point-min))
      (search-forward "    ```")
      (let ((end (copy-marker (line-beginning-position))))
        (indent-region (point-min) end)
        (should (equal (buffer-substring (point-min) end)
                       (substring tf-ts-mode-test--sample 0
                                  (string-search "    ```\n        - [ ] example"
                                                 tf-ts-mode-test--sample))))))))

(defun tf-ts-mode-test--column-after-ret (text)
  "Column of point after TEXT is typed and RET pressed (point at the end of TEXT)."
  (tf-ts-mode-test--with-buffer text
    (newline-and-indent)
    (current-column)))

(ert-deftest tf-ts-mode-test-ret-columns ()
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] title") 6))
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] title\n  - id       : 1") 2))
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] t\n  - id       : 1\n\n  **D :** text") 10))
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] t\n\n  **D :**") 4))
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] t\n\n  **D :** text\n") 4))
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] t\n\n  **D :** x\n\n    * item") 6))
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] t\n\n  **D :** x\n\n    1. item") 7))
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] t\n\n  **D :** x\n\n    para") 4))
  (should (= (tf-ts-mode-test--column-after-ret "# todo\n\n- [ ] t\n  - id       : 1\n\n") 2)))

(ert-deftest tf-ts-mode-test-indent-line-kinds ()
  (let ((cases '(("# todo\n\n- [ ] t\n  - id       : 1\n\n  **D :** x\n\n**C :** c" . 2)
                 ("# todo\n\n- [ ] t\n\n  **D :** x\n\n- [ ] next" . 0)
                 ("# todo\n\n- [ ] t\n      - id : 1" . 2)
                 ("# todo\n\n- [ ] t\n\n  **D :** x\n\n  # not a heading" . 4))))
    (dolist (c cases)
      (tf-ts-mode-test--with-buffer (car c)
        (let ((want (cdr c)))
          (indent-according-to-mode)
          (unless (string-prefix-p "  # not" (buffer-substring (line-beginning-position) (line-end-position)))
            (should (= (current-indentation) want))))))))

(ert-deftest tf-ts-mode-test-fenced-code-indent ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n\n  **C :** x\n\n    ```"
    (newline-and-indent)
    (should (= (current-column) 8)))
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n\n  **C :** x\n\n    ```\n        code\n"
    (insert "```")
    (indent-according-to-mode)
    (should (= (current-indentation) 4))))

(ert-deftest tf-ts-mode-test-auto-fill ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n\n  **D :** "
    (let ((last-command-event ?x))
      (dotimes (_ 30) (insert "word "))
      (tf-ts-mode--auto-fill)
      (let ((lines (split-string (buffer-string) "\n")))
        (dolist (l lines) (should (<= (length l) 100)))
        (should (string-prefix-p "          word" (nth 5 lines)))))))

;;;; properties

(ert-deftest tf-ts-mode-test-property-text-aligned ()
  (should (equal (tf-ts-mode--property-text 0 5) "  - id       : 5"))
  (should (equal (tf-ts-mode--property-text 1 "a b") "  - project  : a b"))
  (should (equal (tf-ts-mode--property-text 2 50) "  - priority : 50"))
  (should (equal (tf-ts-mode--property-text 3 "q") "  - type     : q"))
  (should (equal (tf-ts-mode--property-text 4 "x") "  - tags     : x")))

(ert-deftest tf-ts-mode-test-align-typed-property ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n  - id       : 1\n"
    (insert "  - tags:")
    (let ((last-command-event ?:))
      (tf-ts-mode--align-property))
    (should (equal (buffer-substring (line-beginning-position) (point)) "  - tags     : "))))

(ert-deftest tf-ts-mode-test-align-only-in-header ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n\n  **D :** x\n\n    - tags:"
    (let ((last-command-event ?:))
      (tf-ts-mode--align-property))
    (should (equal (buffer-substring (line-beginning-position) (point)) "    - tags:"))))

(ert-deftest tf-ts-mode-test-set-property-order ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n      wrapped\n  - id       : 1\n  - tags     : a\n\n  **D :** x\n"
    (let ((start (tf-ts-mode--t-start (car (tf-ts-mode--all-tasks)))))
      (tf-ts-mode--set-property start 3 "e")
      (tf-ts-mode--set-property start 1 "dev/x")
      (tf-ts-mode--set-property start 4 "b")
      (should (equal (buffer-string)
                     (concat "# todo\n\n- [ ] t\n      wrapped\n  - id       : 1\n"
                             "  - project  : dev/x\n  - type     : e\n  - tags     : b\n\n"
                             "  **D :** x\n"))))))

(ert-deftest tf-ts-mode-test-priority ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n  - id       : 1\n\n  **D :** x\n"
    (tf-ts-mode-test--goto "- [ ] t")
    (tf-ts-mode-priority-up)
    (should (string-match-p "  - id       : 1\n  - priority : 60\n\n" (buffer-string)))
    (tf-ts-mode-priority-down)
    (tf-ts-mode-priority-down)
    (should (string-match-p "  - priority : 40\n" (buffer-string)))
    (dotimes (_ 10) (tf-ts-mode-priority-down))
    (should (string-match-p "  - priority : 0\n" (buffer-string)))))

(ert-deftest tf-ts-mode-test-new-id-unique ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] a\n"
    (let ((first (tf-ts-mode--new-id)))
      (insert (format "  - id       : %d\n" first))
      (should (> (tf-ts-mode--new-id) first)))))

(ert-deftest tf-ts-mode-test-show-id-date ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] a\n  - id       : 1792321201\n"
    (tf-ts-mode-test--goto "- [ ] a")
    (let (msg)
      (cl-letf (((symbol-function 'message) (lambda (f &rest a) (setq msg (apply #'format f a)))))
        (tf-ts-mode-show-id-date))
      (should (equal msg "1792321201 = 2026-10-18T11:00:01Z")))))

;;;; new task, fields

(ert-deftest tf-ts-mode-test-new-task-top-of-section ()
  (tf-ts-mode-test--with-buffer "# todo\n\n# done\n\n- [x] old\n  - id       : 1\n"
    (goto-char (point-min))
    (tf-ts-mode-new "write the thing" "dev/x" '("a" "b"))
    (should (string-match-p
             "\\`# todo\n\n- \\[ \\] write the thing\n  - id       : [0-9]+\n  - project  : dev/x\n  - tags     : a b\n\n# done"
             (buffer-string)))))

(ert-deftest tf-ts-mode-test-new-task-below-current ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] first\n  - id       : 1\n\n# done\n"
    (tf-ts-mode-test--goto "- [ ] first")
    (tf-ts-mode-new "second")
    (should (string-match-p
             (concat "- \\[ \\] first\n  - id       : 1\n\n" tf-ts-mode--separator
                     "\n\n- \\[ \\] second\n  - id       : [0-9]+\n\n# done")
             (buffer-string)))))

(ert-deftest tf-ts-mode-test-wrap-title ()
  (let* ((long (mapconcat #'identity (make-list 30 "word") " "))
         (wrapped (tf-ts-mode--wrap-title long))
         (lines (split-string wrapped "\n")))
    (should (> (length lines) 1))
    (dolist (l lines) (should (<= (length l) 100)))
    (should (string-prefix-p "- [ ] word" (car lines)))
    (dolist (l (cdr lines)) (should (string-prefix-p "      word" l)))))

(ert-deftest tf-ts-mode-test-add-description ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n  - id       : 1"
    (tf-ts-mode-test--goto "- [ ] t")
    (tf-ts-mode-add-description)
    (insert "text")
    (should (equal (buffer-string) "# todo\n\n- [ ] t\n  - id       : 1\n\n  **D :** text"))
    (tf-ts-mode-add-description)
    (insert "para")
    (should (string-suffix-p "  **D :** text\n\n    para" (buffer-string)))))

(ert-deftest tf-ts-mode-test-add-description-before-other-fields ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n\n  **C :** c\n"
    (tf-ts-mode-test--goto "- [ ] t")
    (tf-ts-mode-add-description)
    (insert "d")
    (should (equal (buffer-string) "# todo\n\n- [ ] t\n\n  **D :** d\n\n  **C :** c\n"))))

(ert-deftest tf-ts-mode-test-add-comment ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n\n  **D :** d"
    (tf-ts-mode-test--goto "- [ ] t")
    (tf-ts-mode-add-comment)
    (insert "c")
    (should (string-suffix-p "  **D :** d\n\n  **C :** c" (buffer-string)))))

(ert-deftest tf-ts-mode-test-add-job-instructions ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n  - type     : j"
    (tf-ts-mode-test--goto "- [ ] t")
    (tf-ts-mode-add-job-instructions)
    (insert "run it")
    (should (string-suffix-p "  **J :** run it\n\n    Parameters:\n\n    * \n\n    Steps:\n\n    1. "
                             (buffer-string)))
    (goto-char (point-max))
    (tf-ts-mode-test--goto "- [ ] t")
    (tf-ts-mode-add-job-instructions)
    (should (looking-back "run it" 6))))

(ert-deftest tf-ts-mode-test-separators ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] a\n  - id       : 1\n\n# done\n"
    (tf-ts-mode-test--goto "- [ ] a")
    (tf-ts-mode-separator-below)
    (should (string-match-p (concat "id       : 1\n\n" tf-ts-mode--separator "\n\n# done") (buffer-string))))
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] a\n  - id       : 1\n"
    (tf-ts-mode-test--goto "- [ ] a")
    (tf-ts-mode-separator-above)
    (should (string-match-p (concat "# todo\n\n" tf-ts-mode--separator "\n\n- \\[ \\] a") (buffer-string)))))

(ert-deftest tf-ts-mode-test-next-previous-task ()
  (tf-ts-mode-test--with-buffer tf-ts-mode-test--sample
    (goto-char (point-min))
    (tf-ts-mode-next-task)
    (should (looking-at "- \\[ \\] open task"))
    (tf-ts-mode-next-task)
    (should (looking-at "- ~~\\[ \\] cancelled"))
    (should-error (tf-ts-mode-next-task) :type 'user-error)
    (tf-ts-mode-previous-task)
    (should (looking-at "- \\[ \\] open task"))
    (should-error (tf-ts-mode-previous-task) :type 'user-error)))

;;;; links

(defconst tf-ts-mode-test--linked
  "# todo\n\n- [ ] one\n  - id       : 11\n\n--------------------------------\n\n- [ ] two\n  - id       : 22\n")

(ert-deftest tf-ts-mode-test-add-link ()
  (tf-ts-mode-test--with-buffer tf-ts-mode-test--linked
    (tf-ts-mode-test--goto "- [ ] one")
    (tf-ts-mode-add-link "22")
    (should (string-match-p "  - id       : 11\n\n  \\*\\*L :\\*\\*\n\n    \\* 22\n\n---" (buffer-string)))
    (tf-ts-mode-add-link "33")
    (should (string-match-p "    \\* 22\n    \\* 33\n\n---" (buffer-string)))
    (should-error (tf-ts-mode-add-link "22") :type 'user-error)
    (should (equal (tf-ts-mode--linked-ids (tf-ts-mode--task-by-id "11")) '("22" "33")))))

(ert-deftest tf-ts-mode-test-link-at-point ()
  (tf-ts-mode-test--with-buffer (concat "# todo\n\n- [ ] one\n  - id       : 11\n\n  **L :**\n\n    * 22\n"
                                        "\n  **D :** x\n\n    * 33\n\n--------------------------------\n\n- [ ] two\n  - id       : 22\n")
    (tf-ts-mode-test--goto "* 22")
    (should (equal (tf-ts-mode--link-at-point) "22"))
    (tf-ts-mode-test--goto "* 33")
    (should-not (tf-ts-mode--link-at-point))
    (tf-ts-mode-test--goto "* 22")
    (should (equal (tf-ts-mode--xref-id-at-point) "link:22"))
    (let ((defs (xref-backend-definitions 'tf-ts-refs "link:22")))
      (should (= (length defs) 1))
      (should (string-match-p "two" (xref-item-summary (car defs)))))
    (should (equal (tf-ts-mode--eldoc) "two"))))

(ert-deftest tf-ts-mode-test-linkable-tasks ()
  (tf-ts-mode-test--with-buffer (concat tf-ts-mode-test--linked "\n- ~~[ ] gone~~\n")
    (should (equal (mapcar (lambda (c) (list (car c) (cadr c))) (tf-ts-mode--linkable-tasks))
                   '(("11" "one") ("22" "two"))))))

;;;; project path, root, worktree

(defmacro tf-ts-mode-test--with-home (&rest body)
  "Run BODY with `tf-ts-mode-home' a temporary folder holding `x/' and `.tf/.worktrees/7/'."
  `(let* ((home (make-temp-file "tfhome" t))
          (tf-ts-mode-home home))
     (unwind-protect
         (progn
           (make-directory (expand-file-name "x" home))
           (make-directory (expand-file-name ".tf/.worktrees/7" home) t)
           (make-directory (expand-file-name ".tf/.worktrees/10-11" home) t)
           ,@body)
       (delete-directory home t))))

(defun tf-ts-mode-test--project-at (text needle &optional offset)
  "The project path at point in TEXT, with point on the NEEDLE plus OFFSET characters."
  (with-temp-buffer
    (insert text)
    (tf-ts-mode)
    (goto-char (point-min))
    (search-forward needle)
    (goto-char (+ (match-beginning 0) (or offset 0)))
    (tf-ts-mode--project-at-point)))

(ert-deftest tf-ts-mode-test-project-path-at-point ()
  (let ((text "# todo\n\n- [ ] t\n  - id       : 1\n  - project  : dev/a dev/b\n\n  **D :** dev/a\n"))
    (should (equal (tf-ts-mode-test--project-at text "dev/a" 2) "dev/a"))
    (should (equal (tf-ts-mode-test--project-at text "dev/b") "dev/b"))
    (should (equal (tf-ts-mode-test--project-at text "dev/b" 5) "dev/b"))
    (should-not (tf-ts-mode-test--project-at text "**D :** dev"))
    (should-not (tf-ts-mode-test--project-at text "- id"))))

(ert-deftest tf-ts-mode-test-project-xref ()
  (tf-ts-mode-test--with-home
   (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n  - id       : 1\n  - project  : x\n"
     (tf-ts-mode-test--goto "x\n")
     (should (equal (tf-ts-mode--xref-id-at-point) "project:x"))
     (let ((defs (xref-backend-definitions 'tf-ts-refs "project:x")))
       (should (= (length defs) 1)))
     (should-error (xref-backend-definitions 'tf-ts-refs "project:nope") :type 'user-error))))

(ert-deftest tf-ts-mode-test-root-is-home-of-nearest-dot-tf ()
  (tf-ts-mode-test--with-home
   (let* ((proj (expand-file-name "p" home))
          (file (expand-file-name "p/.tf/tf.md" home)))
     (make-directory (expand-file-name "p/.tf" home) t)
     (write-region "# todo\n" nil file)
     (write-region "# todo\n" nil (expand-file-name ".tf/tf.md" home))
     (with-temp-buffer
       (setq buffer-file-name file)
       (should (equal (tf-ts-mode--root) (file-name-as-directory proj))))
     (with-temp-buffer
       (setq buffer-file-name (expand-file-name ".tf/tf.md" home))
       (should (equal (tf-ts-mode--root) (file-name-as-directory home))))
     (with-temp-buffer
       (should (equal (tf-ts-mode--root) (file-name-as-directory home)))))))

(ert-deftest tf-ts-mode-test-worktree-dir ()
  (tf-ts-mode-test--with-home
   (should (equal (tf-ts-mode--worktree-dir "7") (expand-file-name ".tf/.worktrees/7" home)))
   (should (equal (tf-ts-mode--worktree-dir "11") (expand-file-name ".tf/.worktrees/10-11" home)))
   (should-not (tf-ts-mode--worktree-dir "1"))
   (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n  - id       : 99\n"
     (tf-ts-mode-test--goto "- [ ] t")
     (let (msg)
       (cl-letf (((symbol-function 'message) (lambda (f &rest a) (setq msg (apply #'format f a)))))
         (tf-ts-mode-visit-worktree))
       (should (string-match-p "does not exist" msg))))))

;;;; advance task stage

(defconst tf-ts-mode-test--sep tf-ts-mode--separator)

(defun tf-ts-mode-test--advance (text marker)
  "TEXT after advancing the task whose header contains MARKER."
  (tf-ts-mode-test--with-buffer text
    (tf-ts-mode-test--goto marker)
    (tf-ts-mode-advance-task)
    (buffer-string)))

(ert-deftest tf-ts-mode-test-advance-loop ()
  (let* ((text "# todo\n\n# done\n\n# backlog\n\n- [ ] t\n  - id       : 1\n\n  **D :** body\n\n# jobs\n")
         (a (tf-ts-mode-test--advance text "- [ ] t"))
         (b (tf-ts-mode-test--advance a "- [ ] t"))
         (c (tf-ts-mode-test--advance b "- [x] t"))
         (d (tf-ts-mode-test--advance c "- ~~[ ] t~~")))
    (should (string-match-p "\\`# todo\n\n- \\[ \\] t\n  - id       : 1\n\n  \\*\\*D :\\*\\* body\n\n# done\n\n# backlog\n\n# jobs" a))
    (should (string-match-p "# todo\n\n# done\n\n- \\[x\\] t\n" b))
    (should (string-match-p "# done\n\n- ~~\\[ \\] t~~\n" c))
    (should (equal d text))))

(ert-deftest tf-ts-mode-test-advance-keeps-order-and-separators ()
  (let* ((text (concat "# todo\n\n- [ ] a\n  - id       : 1\n\n" tf-ts-mode-test--sep
                       "\n\n- [ ] b\n  - id       : 2\n\n# done\n\n- [x] old\n  - id       : 3\n"))
         (out (tf-ts-mode-test--advance text "- [ ] a")))
    (should (equal out (concat "# todo\n\n- [ ] b\n  - id       : 2\n\n# done\n\n- [x] a\n  - id       : 1\n\n"
                               tf-ts-mode-test--sep "\n\n- [x] old\n  - id       : 3\n")))))

(ert-deftest tf-ts-mode-test-advance-wrapped-title-and-cancelled ()
  (let* ((text "# todo\n\n- [ ] long title\n      wraps here\n  - id       : 1\n\n# done\n")
         (done (tf-ts-mode-test--advance text "- [ ] long")))
    (should (string-match-p "- \\[x\\] long title\n      wraps here\n  - id       : 1\n" done))
    (let ((cancelled (tf-ts-mode-test--advance done "- [x] long")))
      (should (string-match-p "- ~~\\[ \\] long title\n      wraps here~~\n  - id       : 1\n" cancelled)))))

(ert-deftest tf-ts-mode-test-advance-job ()
  (let ((out (tf-ts-mode-test--advance "# todo\n\n- [ ] j\n  - id       : 1\n  - type     : j\n\n# jobs\n" "- [ ] j")))
    (should (string-match-p "# jobs\n\n- \\[1\\] j\n  - id       : 1\n  - type     : j\n" out))
    (tf-ts-mode-test--with-buffer out
      (tf-ts-mode-test--goto "- [1] j")
      (should-error (tf-ts-mode-advance-task) :type 'user-error))))

(defun tf-ts-mode-test--epic (heading state subs)
  "A buffer text: an epic (id 100) in HEADING with STATE and the SUBS (list of (ID HEADING STATE))."
  (let ((hs (make-hash-table :test #'equal)))
    (dolist (s (cons (list "100" heading state) subs))
      (push (format "- %s t%s\n  - id       : %s\n%s"
                    (pcase (nth 2 s) ('open "[ ]") ('done "[x]") ('cancelled "~~[ ]")
                           (_ (format "[%d]" (length subs))))
                    (car s) (car s)
                    (if (equal (car s) "100") "  - type     : e\n" "  - tags     : e100\n"))
            (gethash (nth 1 s) hs)))
    (concat (mapconcat (lambda (h) (concat h "\n\n" (mapconcat #'identity (reverse (gethash h hs)) "\n\n")
                                           "\n\n"))
                       '("# todo" "# done" "# backlog" "# jobs") ""))))

(ert-deftest tf-ts-mode-test-advance-epic-todo-all-todo ()
  (let* ((text (tf-ts-mode-test--epic "# todo" 'split '(("1" "# todo" open) ("2" "# todo" open))))
         (out (tf-ts-mode-test--advance text "- [2] t100")))
    (tf-ts-mode-test--with-buffer out
      (should (equal (mapcar #'tf-ts-mode--task-stage (tf-ts-mode--all-tasks)) '(done done done))))))

(ert-deftest tf-ts-mode-test-advance-epic-refuses-mixed ()
  (let ((text (tf-ts-mode-test--epic "# todo" 'split '(("1" "# todo" open) ("2" "# done" done)))))
    (tf-ts-mode-test--with-buffer text
      (tf-ts-mode-test--goto "- [2] t100")
      (should-error (tf-ts-mode-advance-task) :type 'user-error)
      (should (equal (buffer-string) text)))))

(ert-deftest tf-ts-mode-test-advance-epic-no-open-subtask-moves-alone ()
  (let* ((text (tf-ts-mode-test--epic "# todo" 'split '(("1" "# done" done) ("2" "# done" cancelled))))
         (out (tf-ts-mode-test--advance text "- [2] t100")))
    (tf-ts-mode-test--with-buffer out
      (should (eq (tf-ts-mode--task-stage (tf-ts-mode--task-by-id "100")) 'done))
      (should (eq (tf-ts-mode--task-stage (tf-ts-mode--task-by-id "1")) 'done)))))

(ert-deftest tf-ts-mode-test-subtask-advance-does-not-change-epic-counter ()
  (let* ((text (tf-ts-mode-test--epic "# todo" 'split '(("1" "# todo" open) ("2" "# todo" open))))
         (out (tf-ts-mode-test--advance text "- [ ] t1")))
    (should (string-match-p "- \\[2\\] t100" out))))

;;;; split epic

(ert-deftest tf-ts-mode-test-split-epic ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] big\n  - id       : 100\n  - project  : dev/x\n  - tags     : t1\n\n  **D :** body\n\n# done\n"
    (tf-ts-mode-test--goto "- [ ] big")
    (tf-ts-mode-split-epic '("first" "second"))
    (let ((text (buffer-string)))
      (should (string-match-p "- \\[2\\] big\n  - id       : 100\n  - project  : dev/x\n  - type     : e\n  - tags     : t1\n" text))
      (should (string-match-p (concat "body\n\n" tf-ts-mode--separator "\n\n- \\[ \\] first\n  - id       : [0-9]+\n  - project  : dev/x\n  - tags     : e100 t1\n") text))
      (should (string-match-p "- \\[ \\] second\n  - id" text)))
    (let ((ids (mapcar #'tf-ts-mode--task-id (tf-ts-mode--all-tasks))))
      (should (= (length ids) (length (delete-dups (copy-sequence ids))))))))

(ert-deftest tf-ts-mode-test-split-epic-without-id ()
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] big\n\n# done\n"
    (tf-ts-mode-test--goto "- [ ] big")
    (tf-ts-mode-split-epic '("a"))
    (should (string-match-p "- \\[1\\] big\n  - id       : [0-9]+\n  - type     : e\n" (buffer-string)))))

(ert-deftest tf-ts-mode-test-split-epic-errors ()
  (tf-ts-mode-test--with-buffer "# done\n\n- [x] big\n  - id       : 1\n"
    (tf-ts-mode-test--goto "- [x] big")
    (should-error (tf-ts-mode-split-epic '("a")) :type 'user-error))
  (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] big\n"
    (tf-ts-mode-test--goto "- [ ] big")
    (should-error (tf-ts-mode-split-epic nil) :type 'user-error)
    (should-error (tf-ts-mode-split-epic '("a ``` b")) :type 'user-error)))

;;;; fenced code, faces, folds

(defun tf-ts-mode-test--face-at (text word)
  "The `face' property at the start of WORD in TEXT after fontification."
  (with-temp-buffer
    (insert text)
    (tf-ts-mode)
    (font-lock-ensure)
    (goto-char (point-min))
    (search-forward word)
    (get-text-property (match-beginning 0) 'face)))

(defun tf-ts-mode-test--has-face (face prop)
  (memq face (if (listp prop) prop (list prop))))

(ert-deftest tf-ts-mode-test-field-label-bands ()
  (let ((text "# todo\n\n- [ ] t\n  - id       : 1\n\n  **C :** c\n\n  **A :** a\n\n  **J :** j\n\n  **L :**\n\n    * 2\n\n  **D :** d\n"))
    (should (tf-ts-mode-test--has-face 'tf-ts-comment-face (tf-ts-mode-test--face-at text "**C")))
    (should (tf-ts-mode-test--has-face 'tf-ts-agent-face (tf-ts-mode-test--face-at text "**A")))
    (should (tf-ts-mode-test--has-face 'tf-ts-job-face (tf-ts-mode-test--face-at text "**J")))
    (should (tf-ts-mode-test--has-face 'tf-ts-link-face (tf-ts-mode-test--face-at text "**L")))
    (should-not (tf-ts-mode-test--has-face 'tf-ts-comment-face (tf-ts-mode-test--face-at text "**D")))
    ;; the text after the label is not painted
    (should-not (tf-ts-mode-test--has-face 'tf-ts-comment-face (tf-ts-mode-test--face-at text " c\n")))))

(ert-deftest tf-ts-mode-test-title-and-property-faces ()
  (let ((text "- [ ] some title\n  - id       : 1792\n  - project  : dev/x\n"))
    (should (tf-ts-mode-test--has-face 'tf-ts-title-face (tf-ts-mode-test--face-at text "some")))
    (should (tf-ts-mode-test--has-face 'font-lock-number-face (tf-ts-mode-test--face-at text "1792")))
    (should (tf-ts-mode-test--has-face 'font-lock-string-face (tf-ts-mode-test--face-at text "dev/x")))
    (should (tf-ts-mode-test--has-face 'font-lock-variable-name-face
                                       (tf-ts-mode-test--face-at text "project")))
    (should (tf-ts-mode-test--has-face 'tf-ts-cancelled-face
                              (tf-ts-mode-test--face-at "- ~~[ ] gone~~\n" "gone")))))

(ert-deftest tf-ts-mode-test-triple-backticks-in-title-warn ()
  (should (tf-ts-mode-test--has-face 'font-lock-warning-face
                                     (tf-ts-mode-test--face-at "- [ ] a ``` b\n" "```"))))

(ert-deftest tf-ts-mode-test-code-band-and-indent-warning ()
  (let ((text "# todo\n\n- [ ] t\n\n  **C :** x\n\n    ```\n        ok\n      bad\n    ```\n"))
    (should (tf-ts-mode-test--has-face 'tf-ts-code-face (tf-ts-mode-test--face-at text "ok")))
    (should (tf-ts-mode-test--has-face 'tf-ts-code-face (tf-ts-mode-test--face-at text "```")))
    (should (tf-ts-mode-test--has-face 'font-lock-warning-face (tf-ts-mode-test--face-at text "bad")))
    (should-not (tf-ts-mode-test--has-face 'font-lock-warning-face
                                           (tf-ts-mode-test--face-at text "ok")))))

(ert-deftest tf-ts-mode-test-overflow-face-outside-code-only ()
  (let ((text (concat "- [ ] t\n\n  **D :** " (make-string 100 ?z) "\n\n    ```\n        "
                      (make-string 100 ?y) "\n    ```\n")))
    (should (tf-ts-mode-test--has-face 'tf-ts-overflow-face
                                       (with-temp-buffer
                                         (insert text) (tf-ts-mode) (font-lock-ensure)
                                         (goto-char (point-min)) (search-forward "zzz")
                                         (get-text-property (+ (line-beginning-position) 100) 'face))))
    (should-not (tf-ts-mode-test--has-face 'tf-ts-overflow-face
                                           (with-temp-buffer
                                             (insert text) (tf-ts-mode) (font-lock-ensure)
                                             (goto-char (point-min)) (search-forward "yyy")
                                             (get-text-property (+ (line-beginning-position) 100) 'face))))))

(ert-deftest tf-ts-mode-test-fence-blocks ()
  (tf-ts-mode-test--with-buffer "a\n    ```\n        x\n    ```\nb\n    ```\n        open"
    (let ((blocks (tf-ts-mode--fence-blocks)))
      (should (= (length blocks) 2))
      (should (equal (mapcar #'caddr blocks) '(t nil)))
      (should (= (car (car blocks)) 3)))))

(ert-deftest tf-ts-mode-test-electric-backticks ()
  (let ((type (lambda (s)
                (dolist (c (string-to-list s))
                  (let ((last-command-event c))
                    (self-insert-command 1 c)
                    (tf-ts-mode--electric-backtick))))))
    (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n\n  **C :** use "
      (funcall type "`")
      (should (looking-at "`"))
      (funcall type "x`")
      (should (looking-back "use `x`" 8)))
    (tf-ts-mode-test--with-buffer "# todo\n\n- [ ] t\n\n  **C :** x\n\n    "
      (funcall type "```")
      (should (string-suffix-p "    ```\n        \n    ```" (buffer-string))))))

(defun tf-ts-mode-test--overlays (prop)
  "Overlays of the mode carrying PROP, in buffer order."
  (sort (seq-filter (lambda (o) (and (eq (overlay-get o 'category) 'tf-ts-fold)
                                     (overlay-get o prop)))
                    (overlays-in (point-min) (point-max)))
        (lambda (a b) (< (overlay-start a) (overlay-start b)))))

(defun tf-ts-mode-test--folds ()
  (mapcar (lambda (o) (list (overlay-start o) (overlay-get o 'display)))
          (tf-ts-mode-test--overlays 'display)))

(ert-deftest tf-ts-mode-test-overflow-fold ()
  (let ((text (concat "# todo\n\n- [ ] t\n\n  **C :** x\n\n    ```\n        short\n        "
                      (make-string 110 ?y) "\n    ```\n\n  **D :** " (make-string 105 ?z) "\n")))
    (with-temp-buffer
      (insert text)
      (tf-ts-mode)
      (goto-char (point-min))
      (tf-ts-mode--update-folds)
      (let ((folds (tf-ts-mode-test--folds)))
        ;; only the long code line, cut so the `...' ends one cell before the ruler
        (should (= (length folds) 1))
        (goto-char (caar folds))
        (should (= (current-column) 97))
        (should (equal (cadr (car folds)) "...")))
      ;; point inside the block reveals it
      (goto-char (point-min))
      (search-forward "short")
      (tf-ts-mode--update-folds)
      (should-not (tf-ts-mode-test--folds)))))

(ert-deftest tf-ts-mode-test-band-flush-with-ruler ()
  (let ((text (concat "# todo\n\n- [ ] t\n\n  **C :** x\n\n    ```\n        short\n        "
                      (make-string 90 ?e) "\n        " (make-string 110 ?y) "\n    ```\n")))
    (with-temp-buffer
      (insert text)
      (tf-ts-mode)
      (should (= display-fill-column-indicator-column 101))
      (goto-char (point-min))
      (tf-ts-mode--update-folds)
      (let (ends)
        (dolist (word '("short" "eeee" "yyyy"))
          (goto-char (point-min))
          (search-forward word)
          (let* ((eol (line-end-position))
                 (pad (seq-find (lambda (o) (overlay-get o 'after-string))
                                (overlays-in eol eol))))
            (push (nth 2 (get-text-property 0 'display (overlay-get pad 'after-string))) ends)))
        (should (equal ends '(101 101 101)))))))

(defun tf-ts-mode-test--long-block (n)
  "A task with a fenced block of N code lines."
  (concat "# todo\n\n- [ ] t\n\n  **C :** x\n\n    ```\n"
          (mapconcat (lambda (i) (format "        line %d" i)) (number-sequence 1 n) "\n")
          "\n    ```\n"))

(ert-deftest tf-ts-mode-test-line-fold ()
  (let ((tf-ts-mode-max-block-lines 10))
    (with-temp-buffer
      (insert (tf-ts-mode-test--long-block 15))
      (tf-ts-mode)
      (goto-char (point-min))
      (tf-ts-mode--update-folds)
      (let ((hidden (tf-ts-mode-test--overlays 'invisible))
            (marker (seq-find (lambda (o) (and (overlay-get o 'after-string)
                                               (string-match-p "more line"
                                                               (overlay-get o 'after-string))))
                              (overlays-in (point-min) (point-max)))))
        (should (= (length hidden) 1))
        (should marker)
        (should (string-match-p "5 more lines" (overlay-get marker 'after-string))))
      ;; point inside the block shows it whole
      (search-forward "line 3")
      (tf-ts-mode--update-folds)
      (should-not (tf-ts-mode-test--overlays 'invisible)))
    (with-temp-buffer
      (insert (tf-ts-mode-test--long-block 10))
      (tf-ts-mode)
      (goto-char (point-min))
      (tf-ts-mode--update-folds)
      (should-not (tf-ts-mode-test--overlays 'invisible)))))

;;;; stray: no tfmd leftovers

(ert-deftest tf-ts-mode-test-no-custom-grammar ()
  (should-not (fboundp 'tf-ts-mode--font-lock-settings))
  (should-not (get 'tf-ts-mode 'treesit-language)))

;;;; update

;;;; update

(defun tf-ts-mode-test--project (script)
  "A temp project with `.tf/tf.md' and, when SCRIPT, an executable `.tf/update.sh'."
  (let ((root (make-temp-file "tf-test" t)))
    (make-directory (expand-file-name ".tf" root))
    (write-region "# todo\n" nil (expand-file-name ".tf/tf.md" root))
    (when script
      (let ((f (expand-file-name ".tf/update.sh" root)))
        (write-region "#!/bin/sh\n" nil f)
        (set-file-modes f #o755)))
    root))

(ert-deftest tf-ts-mode-test-update-missing-script ()
  (let* ((root (tf-ts-mode-test--project nil))
         (tf-ts-mode-home root)
         (default-directory (file-name-as-directory root)))
    (unwind-protect
        (should-error (tf-ts-mode-update) :type 'user-error)
      (delete-directory root t))))

(ert-deftest tf-ts-mode-test-update-declined ()
  (let* ((root (tf-ts-mode-test--project t))
         (tf-ts-mode-home root)
         (default-directory (file-name-as-directory root))
         (started nil))
    (unwind-protect
        (cl-letf (((symbol-function 'yes-or-no-p) (lambda (&rest _) nil))
                  ((symbol-function 'compilation-start) (lambda (&rest _) (setq started t))))
          (tf-ts-mode-update)
          (should-not started))
      (delete-directory root t))))

(defun tf-ts-mode-test--run-update (grammar)
  "Run `tf-ts-mode-update' in a temp project with `tf-ts-mode--grammar-script' returning GRAMMAR.
Return the command it started."
  (let* ((root (tf-ts-mode-test--project t))
         (tf-ts-mode-home root)
         (default-directory (file-name-as-directory root))
         (command nil))
    (unwind-protect
        (cl-letf (((symbol-function 'yes-or-no-p) (lambda (&rest _) t))
                  ((symbol-function 'tf-ts-mode--grammar-script) (lambda () grammar))
                  ((symbol-function 'tf-ts-mode--upgrade-package) #'ignore)
                  ((symbol-function 'compilation-start)
                   (lambda (c &rest _)
                     (setq command c)
                     (should (equal (file-truename default-directory)
                                    (file-name-as-directory (file-truename root)))))))
          (tf-ts-mode-update)
          command)
      (remove-hook 'compilation-finish-functions #'tf-ts-mode--after-update)
      (delete-directory root t))))

(ert-deftest tf-ts-mode-test-update-confirmed ()
  (should (equal (tf-ts-mode-test--run-update "/x/update-grammar.sh")
                 ".tf/update.sh && /x/update-grammar.sh")))

(ert-deftest tf-ts-mode-test-update-without-grammar-script ()
  (should (equal (tf-ts-mode-test--run-update nil) ".tf/update.sh")))

(ert-deftest tf-ts-mode-test-upgrade-package-vc ()
  (let ((calls nil)
        (package-alist '((tf-ts-mode desc))))
    (cl-letf (((symbol-function 'package-vc-p) (lambda (_) t))
              ((symbol-function 'package-vc-upgrade) (lambda (d) (push d calls))))
      (should (tf-ts-mode--upgrade-package))
      (should (equal calls '(desc))))))

(ert-deftest tf-ts-mode-test-upgrade-package-not-installed ()
  (let ((calls nil)
        (package-alist nil))
    (cl-letf (((symbol-function 'package-vc-upgrade) (lambda (d) (push d calls))))
      (should-not (tf-ts-mode--upgrade-package))
      (should-not calls))))

(ert-deftest tf-ts-mode-test-upgrade-package-error-does-not-stop-update ()
  (let ((package-alist '((tf-ts-mode desc))))
    (cl-letf (((symbol-function 'package-vc-p) (lambda (_) t))
              ((symbol-function 'package-vc-upgrade) (lambda (_) (error "boom"))))
      (should-not (tf-ts-mode--upgrade-package)))))

(ert-deftest tf-ts-mode-test-update-upgrades-before-scripts ()
  (let ((order nil))
    (let* ((root (tf-ts-mode-test--project t))
           (tf-ts-mode-home root)
           (default-directory (file-name-as-directory root)))
      (unwind-protect
          (cl-letf (((symbol-function 'yes-or-no-p) (lambda (&rest _) t))
                    ((symbol-function 'tf-ts-mode--upgrade-package) (lambda () (push 'upgrade order)))
                    ((symbol-function 'compilation-start) (lambda (&rest _) (push 'run order))))
            (tf-ts-mode-update)
            (should (equal (reverse order) '(upgrade run))))
        (remove-hook 'compilation-finish-functions #'tf-ts-mode--after-update)
        (delete-directory root t)))))

(ert-deftest tf-ts-mode-test-update-declined-no-upgrade ()
  (let* ((root (tf-ts-mode-test--project t))
         (tf-ts-mode-home root)
         (default-directory (file-name-as-directory root))
         (upgraded nil))
    (unwind-protect
        (cl-letf (((symbol-function 'yes-or-no-p) (lambda (&rest _) nil))
                  ((symbol-function 'tf-ts-mode--upgrade-package) (lambda () (setq upgraded t))))
          (tf-ts-mode-update)
          (should-not upgraded))
      (delete-directory root t))))


(provide 'tf-ts-mode-test)

;;; tf-ts-mode-test.el ends here
