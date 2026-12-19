//! Realistic placeholder workspace data for `--demo` mode and automated preview captures.

use chrono::Utc;

use crate::api::{
    Assignment, CalendarEvent, CalendarEventCourse, CompletionData, Conversation,
    ConversationMember, ConversationMessage, Course, CourseModule, CourseSection, Forum,
    ForumDiscussion, ForumPost, ForumPostAuthor, GradeItem, ModuleContent, ModuleDate, PageModule,
    PopupNotification, QuizAccessInfo, QuizAttempt, QuizModule, SiteInfo, SubmissionAttempt,
    SubmissionEditorField, SubmissionFeedback, SubmissionFileArea, SubmissionInfo,
    SubmissionPlugin, SubmissionStatusResponse, SubmittedFile,
};
use crate::core::SavedAccount;
use crate::ui::quiz_view::QuizOverviewData;

use super::state::WorkspaceState;

pub const DEMO_USER_ID: i64 = 1042;
pub const DEMO_PRIMARY_COURSE_ID: i64 = 101;
pub const DEMO_PRIMARY_CONVERSATION_ID: i64 = 701;

/// Builds a synthetic demo account and fully populated [`WorkspaceState`] with zero network access.
pub fn build_demo_session() -> (SavedAccount, WorkspaceState) {
    let now = Utc::now().timestamp();
    let hour = 3600;
    let day = 86_400;

    let account = SavedAccount {
        id: "demo-account".into(),
        site_url: "https://moodle.northbridge.edu".into(),
        site_name: "Northbridge University".into(),
        username: "arivera".into(),
        fullname: "Alex Rivera".into(),
        user_id: DEMO_USER_ID,
        token: "demo-token".into(),
        private_token: None,
        user_picture_url: String::new(),
        last_used_at: now,
        is_active: true,
    };

    let site_info = SiteInfo {
        sitename: "Northbridge University".into(),
        username: "arivera".into(),
        firstname: "Alex".into(),
        lastname: "Rivera".into(),
        fullname: "Alex Rivera".into(),
        lang: "en".into(),
        userid: DEMO_USER_ID,
        siteurl: "https://moodle.northbridge.edu".into(),
        userpictureurl: String::new(),
        release: "4.5.2 (Build: 20260915)".into(),
        version: "2024100702".into(),
        siteid: 1,
    };

    let courses = vec![
        Course {
            id: 101,
            shortname: "CS-301".into(),
            fullname: "Algorithms & Data Structures".into(),
            displayname: Some("CS-301 · Algorithms & Data Structures".into()),
            summary: "<p>Graph algorithms, dynamic programming, amortized analysis, and NP-completeness.</p>".into(),
            startdate: now - 45 * day,
            enddate: now + 60 * day,
            progress: Some(78.0),
            completed: false,
            isfavourite: true,
            hidden: false,
            courseimage: None,
            coursecategory: Some("Computer Science".into()),
            viewurl: Some("https://moodle.northbridge.edu/course/view.php?id=101".into()),
            lastaccess: now - 15 * 60,
        },
        Course {
            id: 102,
            shortname: "CS-340".into(),
            fullname: "Operating Systems".into(),
            displayname: Some("CS-340 · Operating Systems".into()),
            summary: "<p>Processes, threads, virtual memory, file systems, and kernel concurrency.</p>".into(),
            startdate: now - 45 * day,
            enddate: now + 60 * day,
            progress: Some(64.0),
            completed: false,
            isfavourite: true,
            hidden: false,
            courseimage: None,
            coursecategory: Some("Computer Science".into()),
            viewurl: Some("https://moodle.northbridge.edu/course/view.php?id=102".into()),
            lastaccess: now - 2 * hour,
        },
        Course {
            id: 103,
            shortname: "MATH-220".into(),
            fullname: "Linear Algebra".into(),
            displayname: Some("MATH-220 · Linear Algebra".into()),
            summary: "<p>Vector spaces, eigenvalues, orthogonality, SVD, and spectral decomposition.</p>".into(),
            startdate: now - 45 * day,
            enddate: now + 60 * day,
            progress: Some(86.0),
            completed: false,
            isfavourite: true,
            hidden: false,
            courseimage: None,
            coursecategory: Some("Mathematics".into()),
            viewurl: Some("https://moodle.northbridge.edu/course/view.php?id=103".into()),
            lastaccess: now - 5 * hour,
        },
        Course {
            id: 104,
            shortname: "HCI-210".into(),
            fullname: "Human-Computer Interaction".into(),
            displayname: Some("HCI-210 · Human-Computer Interaction".into()),
            summary: "<p>Usability evaluation, interaction design, accessibility, and prototyping.</p>".into(),
            startdate: now - 45 * day,
            enddate: now + 60 * day,
            progress: Some(71.0),
            completed: false,
            isfavourite: false,
            hidden: false,
            courseimage: None,
            coursecategory: Some("Design & Computing".into()),
            viewurl: Some("https://moodle.northbridge.edu/course/view.php?id=104".into()),
            lastaccess: now - day,
        },
        Course {
            id: 105,
            shortname: "STAT-205".into(),
            fullname: "Applied Probability & Statistics".into(),
            displayname: Some("STAT-205 · Applied Probability & Statistics".into()),
            summary: "<p>Distributions, Bayesian inference, hypothesis testing, and regression modeling.</p>".into(),
            startdate: now - 45 * day,
            enddate: now + 60 * day,
            progress: Some(54.0),
            completed: false,
            isfavourite: false,
            hidden: false,
            courseimage: None,
            coursecategory: Some("Mathematics".into()),
            viewurl: Some("https://moodle.northbridge.edu/course/view.php?id=105".into()),
            lastaccess: now - 2 * day,
        },
        Course {
            id: 106,
            shortname: "SE-315".into(),
            fullname: "Software Architecture".into(),
            displayname: Some("SE-315 · Software Architecture".into()),
            summary: "<p>Modular systems, event-driven architecture, reliability, and performance profiling.</p>".into(),
            startdate: now - 45 * day,
            enddate: now + 60 * day,
            progress: Some(92.0),
            completed: false,
            isfavourite: false,
            hidden: false,
            courseimage: None,
            coursecategory: Some("Software Engineering".into()),
            viewurl: Some("https://moodle.northbridge.edu/course/view.php?id=106".into()),
            lastaccess: now - 3 * day,
        },
    ];

    let recent_courses = courses[..4].to_vec();

    let timeline_events = vec![
        CalendarEvent {
            id: 201,
            name: "Lab 4: Shortest Paths & Dijkstra Implementation".into(),
            description: Some("Submit your Rust or C++ implementation along with benchmark plots.".into()),
            modulename: Some("assign".into()),
            eventtype: "due".into(),
            timestart: now + 18 * hour,
            timesort: now + 18 * hour,
            timeduration: 0,
            overdue: false,
            url: None,
            course: Some(CalendarEventCourse {
                id: 101,
                fullname: "Algorithms & Data Structures".into(),
                shortname: "CS-301".into(),
            }),
        },
        CalendarEvent {
            id: 202,
            name: "Quiz 3: Dynamic Programming & Greedy Proofs".into(),
            description: Some("Timed 30-minute quiz covering Lectures 7–9.".into()),
            modulename: Some("quiz".into()),
            eventtype: "close".into(),
            timestart: now + 2 * day + 4 * hour,
            timesort: now + 2 * day + 4 * hour,
            timeduration: 1800,
            overdue: false,
            url: None,
            course: Some(CalendarEventCourse {
                id: 101,
                fullname: "Algorithms & Data Structures".into(),
                shortname: "CS-301".into(),
            }),
        },
        CalendarEvent {
            id: 203,
            name: "Kernel Lab: Page Table Allocator".into(),
            description: Some("Implement copy-on-write fork and pass all unit tests.".into()),
            modulename: Some("assign".into()),
            eventtype: "due".into(),
            timestart: now + 4 * day,
            timesort: now + 4 * day,
            timeduration: 0,
            overdue: false,
            url: None,
            course: Some(CalendarEventCourse {
                id: 102,
                fullname: "Operating Systems".into(),
                shortname: "CS-340".into(),
            }),
        },
        CalendarEvent {
            id: 204,
            name: "Problem Set 6: Eigenvalues & SVD".into(),
            description: Some("Upload a single PDF with complete derivations.".into()),
            modulename: Some("assign".into()),
            eventtype: "due".into(),
            timestart: now + 6 * day,
            timesort: now + 6 * day,
            timeduration: 0,
            overdue: false,
            url: None,
            course: Some(CalendarEventCourse {
                id: 103,
                fullname: "Linear Algebra".into(),
                shortname: "MATH-220".into(),
            }),
        },
        CalendarEvent {
            id: 205,
            name: "Usability Study Report & Prototype Critique".into(),
            description: Some("Summarize findings from five user testing sessions.".into()),
            modulename: Some("assign".into()),
            eventtype: "due".into(),
            timestart: now + 9 * day,
            timesort: now + 9 * day,
            timeduration: 0,
            overdue: false,
            url: None,
            course: Some(CalendarEventCourse {
                id: 104,
                fullname: "Human-Computer Interaction".into(),
                shortname: "HCI-210".into(),
            }),
        },
        CalendarEvent {
            id: 206,
            name: "Bayesian Inference Checkpoint Quiz".into(),
            description: Some("Short checkpoint on conjugate priors and credible intervals.".into()),
            modulename: Some("quiz".into()),
            eventtype: "close".into(),
            timestart: now + 12 * day,
            timesort: now + 12 * day,
            timeduration: 1200,
            overdue: false,
            url: None,
            course: Some(CalendarEventCourse {
                id: 105,
                fullname: "Applied Probability & Statistics".into(),
                shortname: "STAT-205".into(),
            }),
        },
    ];

    let cs301_sections = vec![
        CourseSection {
            id: 300,
            name: "General & Course Info".into(),
            section: 0,
            summary: "<p>Welcome to CS-301! Office hours are Tuesdays and Thursdays 14:00–16:00 in Turing Hall 204.</p>".into(),
            modules: vec![
                CourseModule {
                    id: 3001,
                    url: None,
                    name: "Course Announcements".into(),
                    instance: 501,
                    description: Some("<p>Official lecture updates and exam schedules.</p>".into()),
                    modicon: None,
                    modname: "forum".into(),
                    modplural: Some("Forums".into()),
                    completion: 0,
                    completiondata: None,
                    contents: vec![],
                    dates: vec![],
                },
                CourseModule {
                    id: 3002,
                    url: None,
                    name: "Syllabus & Grading Policy.pdf".into(),
                    instance: 601,
                    description: None,
                    modicon: None,
                    modname: "resource".into(),
                    modplural: Some("Files".into()),
                    completion: 1,
                    completiondata: Some(CompletionData {
                        state: 1,
                        isautomatic: false,
                        uservisible: true,
                    }),
                    contents: vec![ModuleContent {
                        content_type: "file".into(),
                        filename: "CS301-Syllabus-2026.pdf".into(),
                        filepath: "/".into(),
                        filesize: 428_540,
                        fileurl: None,
                        timemodified: now - 40 * day,
                        mimetype: Some("application/pdf".into()),
                        content: None,
                    }],
                    dates: vec![],
                },
            ],
        },
        CourseSection {
            id: 301,
            name: "Week 8 · Shortest Paths & Graph Traversal".into(),
            section: 1,
            summary: "<p>BFS/DFS applications, Dijkstra with binary heaps, Bellman-Ford, and A* heuristics.</p>".into(),
            modules: vec![
                CourseModule {
                    id: 3011,
                    url: None,
                    name: "Lecture 14 Slides — Shortest Paths.pdf".into(),
                    instance: 602,
                    description: None,
                    modicon: None,
                    modname: "resource".into(),
                    modplural: Some("Files".into()),
                    completion: 1,
                    completiondata: Some(CompletionData {
                        state: 1,
                        isautomatic: false,
                        uservisible: true,
                    }),
                    contents: vec![ModuleContent {
                        content_type: "file".into(),
                        filename: "Lecture14-Shortest-Paths.pdf".into(),
                        filepath: "/".into(),
                        filesize: 2_451_200,
                        fileurl: None,
                        timemodified: now - 3 * day,
                        mimetype: Some("application/pdf".into()),
                        content: None,
                    }],
                    dates: vec![],
                },
                CourseModule {
                    id: 3012,
                    url: None,
                    name: "Lab 4: Shortest Paths & Dijkstra Implementation".into(),
                    instance: 401,
                    description: Some("<p>Implement Dijkstra and bidirectional search on OpenStreetMap road graphs.</p>".into()),
                    modicon: None,
                    modname: "assign".into(),
                    modplural: Some("Assignments".into()),
                    completion: 2,
                    completiondata: Some(CompletionData {
                        state: 0,
                        isautomatic: true,
                        uservisible: true,
                    }),
                    contents: vec![],
                    dates: vec![ModuleDate {
                        label: "Due".into(),
                        timestamp: now + 18 * hour,
                    }],
                },
                CourseModule {
                    id: 3013,
                    url: None,
                    name: "Reading Notes: Priority Queue Complexity".into(),
                    instance: 651,
                    description: None,
                    modicon: None,
                    modname: "page".into(),
                    modplural: Some("Pages".into()),
                    completion: 1,
                    completiondata: Some(CompletionData {
                        state: 1,
                        isautomatic: false,
                        uservisible: true,
                    }),
                    contents: vec![],
                    dates: vec![],
                },
            ],
        },
        CourseSection {
            id: 302,
            name: "Week 9 · Dynamic Programming & Greedy Proofs".into(),
            section: 2,
            summary: "<p>Optimal substructure, memoization vs. tabulation, and exchange arguments.</p>".into(),
            modules: vec![
                CourseModule {
                    id: 3021,
                    url: None,
                    name: "Quiz 3: Dynamic Programming & Greedy Proofs".into(),
                    instance: 701,
                    description: Some("<p>10 questions · 30 minute time limit · highest grade kept.</p>".into()),
                    modicon: None,
                    modname: "quiz".into(),
                    modplural: Some("Quizzes".into()),
                    completion: 2,
                    completiondata: Some(CompletionData {
                        state: 0,
                        isautomatic: true,
                        uservisible: true,
                    }),
                    contents: vec![],
                    dates: vec![ModuleDate {
                        label: "Closes".into(),
                        timestamp: now + 2 * day + 4 * hour,
                    }],
                },
                CourseModule {
                    id: 3022,
                    url: None,
                    name: "Lab 3: Balanced Search Trees (Graded)".into(),
                    instance: 402,
                    description: Some("<p>Implement an AVL tree with O(log n) split and join operations.</p>".into()),
                    modicon: None,
                    modname: "assign".into(),
                    modplural: Some("Assignments".into()),
                    completion: 2,
                    completiondata: Some(CompletionData {
                        state: 1,
                        isautomatic: true,
                        uservisible: true,
                    }),
                    contents: vec![],
                    dates: vec![ModuleDate {
                        label: "Due".into(),
                        timestamp: now - 6 * day,
                    }],
                },
            ],
        },
    ];

    let cs301_assignments = vec![
        Assignment {
            id: 401,
            cmid: 3012,
            course: 101,
            name: "Lab 4: Shortest Paths & Dijkstra Implementation".into(),
            intro: concat!(
                "<p>Implement Dijkstra's algorithm with a binary heap and compare runtime against Bellman-Ford on sparse and dense graphs. Attach your source archive and a 2-page PDF report.</p>",
                "<table><thead><tr><th>Graph Dataset</th><th>Vertices</th><th>Edges</th><th>Target Time</th></tr></thead>",
                "<tbody><tr><td>Campus Road Net</td><td>25,000</td><td>62,400</td><td>&lt; 15 ms</td></tr>",
                "<tr><td>Metro Grid</td><td>100,000</td><td>398,000</td><td>&lt; 80 ms</td></tr></tbody></table>",
                "<pre><code class=\"language-rust\">fn relax(dist: &amp;mut [u64], u: usize, v: usize, w: u64) -&gt; bool {\n    if dist[u].saturating_add(w) &lt; dist[v] {\n        dist[v] = dist[u] + w;\n        return true;\n    }\n    false\n}</code></pre>"
            ).into(),
            duedate: now + 18 * hour,
            allowsubmissionsfromdate: now - 7 * day,
            grade: 100,
            introattachments: vec![],
        },
        Assignment {
            id: 402,
            cmid: 3022,
            course: 101,
            name: "Lab 3: Balanced Search Trees".into(),
            intro: "<p>Implement an AVL tree supporting insert, delete, and range count queries.</p>".into(),
            duedate: now - 6 * day,
            allowsubmissionsfromdate: now - 16 * day,
            grade: 100,
            introattachments: vec![],
        },
    ];

    let lab4_status = SubmissionStatusResponse {
        lastattempt: Some(SubmissionAttempt {
            submission: Some(SubmissionInfo {
                status: "new".into(),
                timemodified: 0,
                plugins: vec![],
            }),
            canedit: true,
            cansubmit: true,
            gradingstatus: "notgraded".into(),
        }),
        feedback: None,
    };

    let lab3_status = SubmissionStatusResponse {
        lastattempt: Some(SubmissionAttempt {
            submission: Some(SubmissionInfo {
                status: "submitted".into(),
                timemodified: now - 6 * day - 3 * hour,
                plugins: vec![SubmissionPlugin {
                    plugin_type: "file".into(),
                    name: "File submissions".into(),
                    fileareas: vec![SubmissionFileArea {
                        area: "submission_files".into(),
                        files: vec![SubmittedFile {
                            filename: "avl_tree_arivera.zip".into(),
                            fileurl: String::new(),
                            filesize: 84_920,
                            timemodified: now - 6 * day - 3 * hour,
                        }],
                    }],
                    editorfields: vec![],
                }],
            }),
            canedit: false,
            cansubmit: false,
            gradingstatus: "graded".into(),
        }),
        feedback: Some(SubmissionFeedback {
            gradefordisplay: "96.00 / 100.00".into(),
            gradeddate: now - 3 * day,
            plugins: vec![SubmissionPlugin {
                plugin_type: "comments".into(),
                name: "Feedback comments".into(),
                fileareas: vec![],
                editorfields: vec![SubmissionEditorField {
                    name: "comments".into(),
                    text: "<p>Clean rotation invariants and thorough edge-case tests. Minor deduction for missing benchmark plot labels.</p>".into(),
                }],
            }],
        }),
    };

    let cs301_grades = vec![
        GradeItem {
            id: 801,
            itemname: Some("Lab 1: Asymptotic Analysis & Recurrences".into()),
            itemtype: "mod".into(),
            itemmodule: Some("assign".into()),
            gradeformatted: Some("95.00".into()),
            grademin: Some(0.0),
            grademax: Some(100.0),
            percentageformatted: Some("95.0 %".into()),
            feedback: Some("Well-structured induction proofs.".into()),
            weightformatted: Some("10.0 %".into()),
        },
        GradeItem {
            id: 802,
            itemname: Some("Lab 2: Heaps & Priority Queues".into()),
            itemtype: "mod".into(),
            itemmodule: Some("assign".into()),
            gradeformatted: Some("91.50".into()),
            grademin: Some(0.0),
            grademax: Some(100.0),
            percentageformatted: Some("91.5 %".into()),
            feedback: Some("Great memory layout; watch edge case on empty pop.".into()),
            weightformatted: Some("10.0 %".into()),
        },
        GradeItem {
            id: 803,
            itemname: Some("Quiz 1: Divide & Conquer".into()),
            itemtype: "mod".into(),
            itemmodule: Some("quiz".into()),
            gradeformatted: Some("19.00".into()),
            grademin: Some(0.0),
            grademax: Some(20.0),
            percentageformatted: Some("95.0 %".into()),
            feedback: Some("Strong grasp of Master Theorem cases.".into()),
            weightformatted: Some("5.0 %".into()),
        },
        GradeItem {
            id: 804,
            itemname: Some("Midterm Examination".into()),
            itemtype: "mod".into(),
            itemmodule: Some("quiz".into()),
            gradeformatted: Some("89.00".into()),
            grademin: Some(0.0),
            grademax: Some(100.0),
            percentageformatted: Some("89.0 %".into()),
            feedback: Some("Top decile in graph decomposition section.".into()),
            weightformatted: Some("25.0 %".into()),
        },
        GradeItem {
            id: 805,
            itemname: Some("Lab 3: Balanced Search Trees".into()),
            itemtype: "mod".into(),
            itemmodule: Some("assign".into()),
            gradeformatted: Some("96.00".into()),
            grademin: Some(0.0),
            grademax: Some(100.0),
            percentageformatted: Some("96.0 %".into()),
            feedback: Some("Clean rotation invariants and thorough edge-case tests.".into()),
            weightformatted: Some("10.0 %".into()),
        },
        GradeItem {
            id: 806,
            itemname: Some("Lab 4: Shortest Paths & Dijkstra Implementation".into()),
            itemtype: "mod".into(),
            itemmodule: Some("assign".into()),
            gradeformatted: Some("-".into()),
            grademin: Some(0.0),
            grademax: Some(100.0),
            percentageformatted: Some("-".into()),
            feedback: None,
            weightformatted: Some("10.0 %".into()),
        },
        GradeItem {
            id: 807,
            itemname: Some("Course total".into()),
            itemtype: "course".into(),
            itemmodule: None,
            gradeformatted: Some("92.40".into()),
            grademin: Some(0.0),
            grademax: Some(100.0),
            percentageformatted: Some("92.4 %".into()),
            feedback: None,
            weightformatted: Some("100.0 %".into()),
        },
    ];

    let notifications = vec![
        PopupNotification {
            id: 901,
            subject: "Prof. Elena Vance graded Lab 3: Balanced Search Trees".into(),
            shortenedsubject: Some("Lab 3 graded: 96 / 100".into()),
            text: "Your submission for Lab 3: Balanced Search Trees in CS-301 has been graded (96.00 / 100.00).".into(),
            fullmessage: "Your submission for Lab 3: Balanced Search Trees in CS-301 has been graded (96.00 / 100.00).".into(),
            fullmessagehtml: "<p>Your submission for <b>Lab 3: Balanced Search Trees</b> has been graded: <b>96.00 / 100.00</b>.</p>".into(),
            smallmessage: "Graded 96/100 — Clean rotation invariants and thorough edge-case tests.".into(),
            component: "mod_assign".into(),
            eventtype: "assign_notification".into(),
            contexturl: Some("https://moodle.northbridge.edu/mod/assign/view.php?id=3022".into()),
            contexturlname: Some("Lab 3: Balanced Search Trees".into()),
            timecreated: now - 35 * 60,
            timecreatedpretty: Some("35 mins ago".into()),
            read: false,
            userfromfullname: Some("Prof. Elena Vance".into()),
        },
        PopupNotification {
            id: 902,
            subject: "Deadline reminder: Lab 4 due tomorrow".into(),
            shortenedsubject: Some("Lab 4 due in 18 hours".into()),
            text: "Lab 4: Shortest Paths & Dijkstra Implementation in CS-301 is due tomorrow.".into(),
            fullmessage: "Lab 4: Shortest Paths & Dijkstra Implementation in CS-301 is due tomorrow.".into(),
            fullmessagehtml: String::new(),
            smallmessage: "CS-301 · Submit your source archive and report before 23:59.".into(),
            component: "mod_assign".into(),
            eventtype: "due".into(),
            contexturl: Some("https://moodle.northbridge.edu/mod/assign/view.php?id=3012".into()),
            contexturlname: Some("Lab 4: Shortest Paths & Dijkstra Implementation".into()),
            timecreated: now - 3 * hour,
            timecreatedpretty: Some("3 hours ago".into()),
            read: false,
            userfromfullname: Some("Moodle Calendar".into()),
        },
        PopupNotification {
            id: 903,
            subject: "New post in Course Announcements (CS-340)".into(),
            shortenedsubject: Some("CS-340: Lab office hours extended".into()),
            text: "TA office hours for the Page Table Allocator lab are extended until 19:00 this Thursday.".into(),
            fullmessage: "TA office hours for the Page Table Allocator lab are extended until 19:00 this Thursday.".into(),
            fullmessagehtml: String::new(),
            smallmessage: "TA office hours extended until 19:00 Thursday in Lab 108.".into(),
            component: "mod_forum".into(),
            eventtype: "posts".into(),
            contexturl: Some("https://moodle.northbridge.edu/course/view.php?id=102".into()),
            contexturlname: Some("Operating Systems".into()),
            timecreated: now - 7 * hour,
            timecreatedpretty: Some("7 hours ago".into()),
            read: true,
            userfromfullname: Some("Dr. Marcus Chen".into()),
        },
        PopupNotification {
            id: 904,
            subject: "Quiz 3: Dynamic Programming & Greedy Proofs is now open".into(),
            shortenedsubject: Some("Quiz 3 is open in CS-301".into()),
            text: "Quiz 3 is now open in CS-301. You have 30 minutes once you begin your attempt.".into(),
            fullmessage: "Quiz 3 is now open in CS-301. You have 30 minutes once you begin your attempt.".into(),
            fullmessagehtml: String::new(),
            smallmessage: "CS-301 · 10 questions, 30 min time limit.".into(),
            component: "mod_quiz".into(),
            eventtype: "confirmation".into(),
            contexturl: Some("https://moodle.northbridge.edu/mod/quiz/view.php?id=3021".into()),
            contexturlname: Some("Quiz 3: Dynamic Programming & Greedy Proofs".into()),
            timecreated: now - 14 * hour,
            timecreatedpretty: Some("14 hours ago".into()),
            read: true,
            userfromfullname: Some("Northbridge Moodle".into()),
        },
        PopupNotification {
            id: 905,
            subject: "You have made a submission for Lab 3: Balanced Search Trees".into(),
            shortenedsubject: Some("Lab 3 submission receipt".into()),
            text: "Your file submission avl_tree_arivera.zip was received for Lab 3: Balanced Search Trees.".into(),
            fullmessage: "Your file submission avl_tree_arivera.zip was received for Lab 3: Balanced Search Trees.".into(),
            fullmessagehtml: String::new(),
            smallmessage: "Submitted avl_tree_arivera.zip in CS-301.".into(),
            component: "mod_assign".into(),
            eventtype: "assign_notification".into(),
            contexturl: Some("https://moodle.northbridge.edu/mod/assign/view.php?id=3022".into()),
            contexturlname: Some("Lab 3: Balanced Search Trees".into()),
            timecreated: now - 6 * day,
            timecreatedpretty: Some("6 days ago".into()),
            read: true,
            userfromfullname: Some("Northbridge Moodle".into()),
        },
        PopupNotification {
            id: 906,
            subject: "You earned the Graph Theory Explorer badge".into(),
            shortenedsubject: Some("New badge awarded".into()),
            text: "Congratulations! You completed all Week 8 modules in CS-301 and earned the Graph Theory Explorer badge.".into(),
            fullmessage: "Congratulations! You completed all Week 8 modules in CS-301 and earned the Graph Theory Explorer badge.".into(),
            fullmessagehtml: String::new(),
            smallmessage: "Completed all Week 8 modules in CS-301.".into(),
            component: "moodle".into(),
            eventtype: "badgerecipientnotice".into(),
            contexturl: Some("https://moodle.northbridge.edu/course/view.php?id=101".into()),
            contexturlname: Some("Algorithms & Data Structures".into()),
            timecreated: now - 8 * day,
            timecreatedpretty: Some("8 days ago".into()),
            read: true,
            userfromfullname: Some("Northbridge University".into()),
        },
    ];

    let conv1_messages = vec![
        ConversationMessage {
            id: 1,
            useridfrom: 2001,
            text: "Hi Alex! Great work on Lab 3 — your AVL rebalancing tests were especially clean.".into(),
            timecreated: now - 3 * hour,
        },
        ConversationMessage {
            id: 2,
            useridfrom: DEMO_USER_ID,
            text: "Thanks Prof. Vance! Quick question about Lab 4: should we benchmark on directed road graphs with >50k nodes or is the provided sample set enough?".into(),
            timecreated: now - 2 * hour - 40 * 60,
        },
        ConversationMessage {
            id: 3,
            useridfrom: 2001,
            text: "The provided 25k-node graph is enough for full credit, though testing a larger city slice is a nice bonus if you want to compare heap vs. Fibonacci heap scaling.".into(),
            timecreated: now - 2 * hour - 15 * 60,
        },
        ConversationMessage {
            id: 4,
            useridfrom: DEMO_USER_ID,
            text: "Perfect — I'll include both plots in the report and upload tonight!".into(),
            timecreated: now - 42 * 60,
        },
    ];

    let conv2_messages = vec![
        ConversationMessage {
            id: 10,
            useridfrom: 2002,
            text: "Anyone want to review dynamic programming proofs before Quiz 3 tomorrow?".into(),
            timecreated: now - 5 * hour,
        },
        ConversationMessage {
            id: 11,
            useridfrom: 2003,
            text: "I'm in! Library room 3B at 17:00 works for me.".into(),
            timecreated: now - 4 * hour,
        },
        ConversationMessage {
            id: 12,
            useridfrom: 2002,
            text: "Awesome, bringing practice problems from last semester's exam.".into(),
            timecreated: now - 55 * 60,
        },
    ];

    let conv3_messages = vec![
        ConversationMessage {
            id: 20,
            useridfrom: 2004,
            text: "Hey, I pushed the updated Figma link for our HCI usability report!".into(),
            timecreated: now - day,
        },
    ];

    let conversations = vec![
        Conversation {
            id: DEMO_PRIMARY_CONVERSATION_ID,
            name: None,
            subname: Some("CS-301 Instructor".into()),
            conv_type: 1,
            isfavourite: true,
            ismuted: false,
            isread: true,
            unreadcount: 0,
            members: vec![
                ConversationMember {
                    id: 2001,
                    fullname: "Prof. Elena Vance".into(),
                    profileimageurl: None,
                    isonline: true,
                },
                ConversationMember {
                    id: DEMO_USER_ID,
                    fullname: "Alex Rivera".into(),
                    profileimageurl: None,
                    isonline: true,
                },
            ],
            messages: vec![conv1_messages.last().unwrap().clone()],
        },
        Conversation {
            id: 702,
            name: Some("CS-301 Study Group".into()),
            subname: Some("4 members".into()),
            conv_type: 2,
            isfavourite: true,
            ismuted: false,
            isread: false,
            unreadcount: 2,
            members: vec![
                ConversationMember {
                    id: 2002,
                    fullname: "Maya Patel".into(),
                    profileimageurl: None,
                    isonline: true,
                },
                ConversationMember {
                    id: 2003,
                    fullname: "Liam O'Connor".into(),
                    profileimageurl: None,
                    isonline: false,
                },
            ],
            messages: vec![conv2_messages.last().unwrap().clone()],
        },
        Conversation {
            id: 703,
            name: None,
            subname: Some("HCI-210 Partner".into()),
            conv_type: 1,
            isfavourite: false,
            ismuted: false,
            isread: true,
            unreadcount: 0,
            members: vec![ConversationMember {
                id: 2004,
                fullname: "Sofia Lindqvist".into(),
                profileimageurl: None,
                isonline: false,
            }],
            messages: vec![conv3_messages.last().unwrap().clone()],
        },
    ];

    let unread_notifications = notifications.iter().filter(|n| !n.read).count() as i64;

    let mut ws = WorkspaceState {
        site_info,
        courses,
        recent_courses,
        timeline_events,
        notifications,
        unread_notifications,
        conversations,
        ..Default::default()
    };

    ws.course_sections
        .insert(DEMO_PRIMARY_COURSE_ID, cs301_sections);
    ws.course_assignments
        .insert(DEMO_PRIMARY_COURSE_ID, cs301_assignments);
    ws.assignment_statuses.insert(401, lab4_status);
    ws.assignment_statuses.insert(402, lab3_status);
    ws.course_grades
        .insert(DEMO_PRIMARY_COURSE_ID, cs301_grades);
    ws.course_pages.insert(
        DEMO_PRIMARY_COURSE_ID,
        vec![PageModule {
            id: 651,
            coursemodule: 3013,
            name: "Reading Notes: Priority Queue Complexity".into(),
            intro: String::new(),
            content: "<p>A binary heap gives O((V + E) log V) time for Dijkstra's algorithm, which outperforms Fibonacci heaps in practice due to cache locality.</p>".into(),
        }],
    );
    ws.course_forums.insert(
        DEMO_PRIMARY_COURSE_ID,
        vec![Forum {
            id: 501,
            cmid: 3001,
            name: "Course Announcements".into(),
            intro: "<p>Official lecture updates and exam schedules.</p>".into(),
        }],
    );
    ws.forum_discussions.insert(
        501,
        vec![ForumDiscussion {
            id: 5101,
            discussion: 5101,
            name: "Midterm grades released + Lab 4 hints".into(),
            subject: "Midterm grades released + Lab 4 hints".into(),
            message: "<p>Midterm grades are now posted in the Gradebook. For Lab 4, remember to ignore stale heap entries once a node has been settled.</p>".into(),
            userfullname: "Prof. Elena Vance".into(),
            timemodified: now - 2 * day,
            numreplies: 1,
            pinned: true,
        }],
    );
    ws.discussion_posts.insert(
        5101,
        vec![ForumPost {
            id: 5201,
            subject: "Midterm grades released + Lab 4 hints".into(),
            message: "<p>Midterm grades are now posted in the Gradebook. For Lab 4, remember to ignore stale heap entries once a node has been settled.</p>".into(),
            timecreated: now - 2 * day,
            author: Some(ForumPostAuthor {
                fullname: "Prof. Elena Vance".into(),
            }),
            parentid: 0,
        }],
    );
    ws.course_quizzes.insert(
        DEMO_PRIMARY_COURSE_ID,
        vec![QuizModule {
            id: 701,
            coursemodule: 3021,
            name: "Quiz 3: Dynamic Programming & Greedy Proofs".into(),
            intro: "<p>Covers optimal substructure, memoization, interval scheduling, and Huffman coding.</p>".into(),
            timeopen: now - day,
            timeclose: now + 2 * day + 4 * hour,
            timelimit: 1800,
            attempts: 2,
            grade: Some(20.0),
            sumgrades: Some(20.0),
            hasfeedback: true,
        }],
    );
    ws.quiz_overviews.insert(
        701,
        QuizOverviewData {
            loading: false,
            access_info: Some(QuizAccessInfo {
                canattempt: true,
                canreviewmyattempts: true,
                accessrules: vec!["Time limit: 30 mins".into(), "Attempts allowed: 2".into()],
                preventaccessreasons: vec![],
            }),
            attempts: vec![QuizAttempt {
                id: 9901,
                quiz: 701,
                userid: DEMO_USER_ID,
                attempt: 1,
                uniqueid: 1,
                layout: "1,2,3,0,4,5,0".into(),
                currentpage: 0,
                state: "finished".into(),
                timestart: now - 10 * hour,
                timefinish: now - 9 * hour - 38 * 60,
                timemodified: now - 9 * hour - 38 * 60,
                sumgrades: Some(18.5),
            }],
            error: None,
        },
    );

    ws.conversation_messages
        .insert(DEMO_PRIMARY_CONVERSATION_ID, conv1_messages);
    ws.conversation_messages.insert(702, conv2_messages);
    ws.conversation_messages.insert(703, conv3_messages);

    (account, ws)
}
