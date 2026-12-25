//! Схема БД и слой данных поверх sql.js (перенос db/migrations.rs + db/repo.rs).
//! Новая версия сразу создаёт актуальную схему (user_version = 10).
(function (global) {
  'use strict';

  const SCHEMA_VERSION = 10;

  const SCHEMA = `
CREATE TABLE teachers (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  note TEXT NOT NULL DEFAULT '',
  color TEXT NOT NULL,
  position_id INTEGER REFERENCES positions(id) ON DELETE SET NULL,
  rate_bp INTEGER NOT NULL DEFAULT 10000,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_teachers_position ON teachers(position_id);

CREATE TABLE subjects (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  alias TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX idx_subjects_name ON subjects(name);
CREATE UNIQUE INDEX idx_subjects_alias ON subjects(alias) WHERE alias <> '';

CREATE TABLE teacher_subjects (
  teacher_id INTEGER NOT NULL REFERENCES teachers(id) ON DELETE CASCADE,
  subject_id INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  PRIMARY KEY (teacher_id, subject_id)
);
CREATE INDEX idx_teacher_subjects_subject ON teacher_subjects(subject_id);

CREATE TABLE positions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  annual_hours INTEGER NOT NULL CHECK (annual_hours > 0),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX idx_positions_name ON positions(name);

CREATE TABLE slot_types (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  alias TEXT NOT NULL DEFAULT '',
  counts_as_lesson INTEGER NOT NULL DEFAULT 1 CHECK (counts_as_lesson IN (0, 1)),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX idx_slot_types_name ON slot_types(name);
CREATE UNIQUE INDEX idx_slot_types_alias ON slot_types(alias) WHERE alias <> '';

CREATE TABLE streams (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX idx_streams_name ON streams(name);

CREATE TABLE groups (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  stream_id INTEGER REFERENCES streams(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX idx_groups_name ON groups(name);
CREATE INDEX idx_groups_stream ON groups(stream_id);

CREATE TABLE locations (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX idx_locations_name ON locations(name);

CREATE TABLE slots (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  weekday INTEGER NOT NULL CHECK (weekday BETWEEN 1 AND 7),
  order_index INTEGER NOT NULL CHECK (order_index BETWEEN 1 AND 5),
  type_id INTEGER NOT NULL REFERENCES slot_types(id),
  duration_minutes INTEGER NOT NULL CHECK (duration_minutes BETWEEN 1 AND 1440),
  rating INTEGER CHECK (rating IS NULL OR rating BETWEEN 1 AND 5),
  description TEXT NOT NULL DEFAULT '',
  once_date TEXT,
  topic_number TEXT NOT NULL DEFAULT '',
  location_id INTEGER REFERENCES locations(id) ON DELETE SET NULL,
  subject_id INTEGER REFERENCES subjects(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_slots_weekday_order ON slots(weekday, order_index);
CREATE INDEX idx_slots_location ON slots(location_id);
CREATE INDEX idx_slots_subject ON slots(subject_id);

CREATE TABLE slot_teachers (
  slot_id INTEGER NOT NULL REFERENCES slots(id) ON DELETE CASCADE,
  teacher_id INTEGER NOT NULL REFERENCES teachers(id) ON DELETE CASCADE,
  PRIMARY KEY (slot_id, teacher_id)
);
CREATE INDEX idx_slot_teachers_teacher ON slot_teachers(teacher_id);

CREATE TABLE slot_groups (
  slot_id INTEGER NOT NULL REFERENCES slots(id) ON DELETE CASCADE,
  group_id INTEGER NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  PRIMARY KEY (slot_id, group_id)
);
CREATE INDEX idx_slot_groups_group ON slot_groups(group_id);

CREATE TABLE slot_controls (
  slot_id INTEGER NOT NULL REFERENCES slots(id) ON DELETE CASCADE,
  date TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (slot_id, date)
);

INSERT INTO slot_types (name, counts_as_lesson) VALUES ('Занятие', 1), ('Перемена', 0);
`;

  const REQUIRED_TABLES = [
    'teachers', 'slots', 'slot_teachers', 'subjects', 'teacher_subjects',
    'positions', 'slot_types', 'streams', 'groups', 'slot_groups',
    'slot_controls', 'locations',
  ];

  function allRows(db, sql, params) {
    const statement = db.prepare(sql);
    try {
      if (params && params.length) statement.bind(params);
      const rows = [];
      while (statement.step()) rows.push(statement.getAsObject());
      return rows;
    } finally {
      statement.free();
    }
  }

  function oneRow(db, sql, params) {
    const rows = allRows(db, sql, params);
    return rows.length ? rows[0] : null;
  }

  function runSql(db, sql, params) {
    db.run(sql, params || []);
  }

  function lastInsertId(db) {
    const row = oneRow(db, 'SELECT last_insert_rowid() AS id', []);
    return row ? row.id : 0;
  }

  function userVersion(db) {
    const row = oneRow(db, 'PRAGMA user_version', []);
    return row ? row.user_version : 0;
  }

  // Дата занятия может прийти объектом Date или строкой ISO.
  function normalizeOnceDate(value) {
    if (value == null) return null;
    if (typeof value === 'string') return value;
    return global.EDU_DATE.formatDbDate(value);
  }

  function sortBy(items, nameOf) {
    items.sort((left, right) => {
      const leftName = String(nameOf(left)).toLowerCase();
      const rightName = String(nameOf(right)).toLowerCase();
      if (leftName < rightName) return -1;
      if (leftName > rightName) return 1;
      const leftRaw = String(nameOf(left));
      const rightRaw = String(nameOf(right));
      if (leftRaw < rightRaw) return -1;
      if (leftRaw > rightRaw) return 1;
      return 0;
    });
    return items;
  }

  class DbError extends Error {}

  function notFound(kind, id) {
    const labels = {
      teacher: 'Преподаватель',
      slot: 'Занятие',
      subject: 'Предмет',
      position: 'Должность',
      slotType: 'Тип занятия',
      stream: 'Поток',
      group: 'Группа',
      location: 'Место проведения',
    };
    return new DbError(`${labels[kind] || 'Запись'} с id ${id} не найден`);
  }

  class Database {
    constructor(connection, onChange) {
      this.db = connection;
      this.db.run('PRAGMA foreign_keys = ON');
      this.onChange = onChange || null;
      this.dirty = false;
    }

    static createEmpty(SQL) {
      const connection = new SQL.Database();
      connection.run('PRAGMA foreign_keys = ON');
      connection.run(SCHEMA);
      connection.run(`PRAGMA user_version = ${SCHEMA_VERSION}`);
      return new Database(connection);
    }

    /// Открывает файл SQLite; поддерживает только схему версии 10.
    static fromBytes(SQL, bytes, onChange) {
      let connection;
      try {
        connection = new SQL.Database(new Uint8Array(bytes));
      } catch (error) {
        throw new DbError(`Не удалось открыть файл базы данных: ${error.message || error}`);
      }
      connection.run('PRAGMA foreign_keys = ON');
      const version = userVersion(connection);
      if (version > SCHEMA_VERSION) {
        connection.close();
        throw new DbError(`Неподдерживаемая версия схемы БД: ${version}`);
      }
      const tables = new Set(
        allRows(
          connection,
          "SELECT name FROM sqlite_master WHERE type = 'table'",
          []
        ).map((row) => row.name)
      );
      const missing = REQUIRED_TABLES.filter((name) => !tables.has(name));
      if (missing.length) {
        connection.close();
        if (version === 0) {
          // Пустой файл: создаём актуальную схему.
          const fresh = Database.createEmpty(SQL);
          return fresh;
        }
        throw new DbError(
          `Файл создан старой версией приложения (схема v${version}). ` +
            'Откройте его в десктоп-версии Edu Scheduler и сохраните, либо начните с новой базы.'
        );
      }
      if (version < SCHEMA_VERSION) {
        connection.close();
        throw new DbError(
          `Файл создан старой версией приложения (схема v${version}). ` +
            'Откройте его в десктоп-версии Edu Scheduler и сохраните, либо начните с новой базы.'
        );
      }
      return new Database(connection, onChange);
    }

    exportBytes() {
      return this.db.export();
    }

    close() {
      this.db.close();
    }

    markDirty() {
      this.dirty = true;
      if (this.onChange) this.onChange();
    }

    transaction(work) {
      this.db.run('BEGIN IMMEDIATE');
      try {
        const result = work();
        this.db.run('COMMIT');
        this.markDirty();
        return result;
      } catch (error) {
        try {
          this.db.run('ROLLBACK');
        } catch (_rollbackError) {
          // транзакция уже сброшена
        }
        throw error;
      }
    }

    // --- Чтение ---

    teachers() {
      const subjectsByTeacher = new Map();
      for (const row of allRows(
        this.db,
        'SELECT teacher_id, subject_id FROM teacher_subjects ORDER BY teacher_id, subject_id',
        []
      )) {
        if (!subjectsByTeacher.has(row.teacher_id)) subjectsByTeacher.set(row.teacher_id, []);
        subjectsByTeacher.get(row.teacher_id).push(row.subject_id);
      }
      const rows = allRows(
        this.db,
        `SELECT id, name, note, color, created_at, updated_at, position_id, rate_bp
         FROM teachers`,
        []
      );
      const teachers = rows.map((row) => ({
        id: row.id,
        name: row.name,
        subjectIds: subjectsByTeacher.get(row.id) || [],
        positionId: row.position_id == null ? null : row.position_id,
        rateBp: row.rate_bp > 0 ? row.rate_bp : 10000,
        note: row.note,
        color: row.color,
        createdAt: row.created_at,
        updatedAt: row.updated_at,
      }));
      return sortBy(teachers, (teacher) => teacher.name);
    }

    subjects() {
      const rows = allRows(
        this.db,
        'SELECT id, name, alias, created_at, updated_at FROM subjects',
        []
      );
      return sortBy(
        rows.map((row) => ({
          id: row.id,
          name: row.name,
          alias: row.alias,
          createdAt: row.created_at,
          updatedAt: row.updated_at,
        })),
        (subject) => subject.name
      );
    }

    positions() {
      const rows = allRows(
        this.db,
        'SELECT id, name, annual_hours, created_at, updated_at FROM positions',
        []
      );
      return sortBy(
        rows.map((row) => ({
          id: row.id,
          name: row.name,
          annualHours: row.annual_hours,
          createdAt: row.created_at,
          updatedAt: row.updated_at,
        })),
        (position) => position.name
      );
    }

    slotTypes() {
      const rows = allRows(
        this.db,
        'SELECT id, name, alias, counts_as_lesson, created_at, updated_at FROM slot_types',
        []
      );
      return sortBy(
        rows.map((row) => ({
          id: row.id,
          name: row.name,
          alias: row.alias,
          countsAsLesson: row.counts_as_lesson !== 0,
          createdAt: row.created_at,
          updatedAt: row.updated_at,
        })),
        (slotType) => slotType.name
      );
    }

    streams() {
      const rows = allRows(this.db, 'SELECT id, name, created_at, updated_at FROM streams', []);
      return sortBy(
        rows.map((row) => ({
          id: row.id,
          name: row.name,
          createdAt: row.created_at,
          updatedAt: row.updated_at,
        })),
        (stream) => stream.name
      );
    }

    groups() {
      const rows = allRows(
        this.db,
        'SELECT id, name, stream_id, created_at, updated_at FROM groups',
        []
      );
      return sortBy(
        rows.map((row) => ({
          id: row.id,
          name: row.name,
          streamId: row.stream_id == null ? null : row.stream_id,
          createdAt: row.created_at,
          updatedAt: row.updated_at,
        })),
        (group) => group.name
      );
    }

    locations() {
      const rows = allRows(
        this.db,
        'SELECT id, name, created_at, updated_at FROM locations',
        []
      );
      return sortBy(
        rows.map((row) => ({
          id: row.id,
          name: row.name,
          createdAt: row.created_at,
          updatedAt: row.updated_at,
        })),
        (location) => location.name
      );
    }

    slots() {
      const teachersBySlot = new Map();
      for (const row of allRows(
        this.db,
        'SELECT slot_id, teacher_id FROM slot_teachers ORDER BY slot_id, teacher_id',
        []
      )) {
        if (!teachersBySlot.has(row.slot_id)) teachersBySlot.set(row.slot_id, []);
        teachersBySlot.get(row.slot_id).push(row.teacher_id);
      }
      const groupsBySlot = new Map();
      for (const row of allRows(
        this.db,
        'SELECT slot_id, group_id FROM slot_groups ORDER BY slot_id, group_id',
        []
      )) {
        if (!groupsBySlot.has(row.slot_id)) groupsBySlot.set(row.slot_id, []);
        groupsBySlot.get(row.slot_id).push(row.group_id);
      }

      const rows = allRows(
        this.db,
        `SELECT id, weekday, order_index, type_id, duration_minutes, rating,
                location_id, description, created_at, updated_at, once_date, topic_number,
                subject_id
         FROM slots ORDER BY weekday, order_index, id`,
        []
      );

      return rows.map((row) => ({
        id: row.id,
        weekday: row.weekday,
        onceDate: row.once_date == null ? null : row.once_date,
        orderIndex: row.order_index,
        typeId: row.type_id,
        durationMinutes: row.duration_minutes,
        rating: row.rating == null ? null : row.rating,
        locationId: row.location_id == null ? null : row.location_id,
        subjectId: row.subject_id == null ? null : row.subject_id,
        topicNumber: row.topic_number,
        description: row.description,
        teacherIds: teachersBySlot.get(row.id) || [],
        groupIds: groupsBySlot.get(row.id) || [],
        createdAt: row.created_at,
        updatedAt: row.updated_at,
      }));
    }

    slotControls() {
      const rows = allRows(
        this.db,
        'SELECT slot_id, date FROM slot_controls ORDER BY date, slot_id',
        []
      );
      return rows.map((row) => ({ slotId: row.slot_id, date: row.date }));
    }

    // --- Запись ---

    saveTeacher(teacher) {
      return this.transaction(() => {
        let id;
        if (teacher.id != null) {
          runSql(
            this.db,
            `UPDATE teachers
             SET name = ?1, note = ?2, color = ?3,
                 position_id = ?4, rate_bp = ?5,
                 updated_at = CURRENT_TIMESTAMP
             WHERE id = ?6`,
            [teacher.name, teacher.note, teacher.color, teacher.positionId, teacher.rateBp, teacher.id]
          );
          if (this.db.getRowsModified() === 0) throw notFound('teacher', teacher.id);
          id = teacher.id;
        } else {
          runSql(
            this.db,
            'INSERT INTO teachers (name, note, color, position_id, rate_bp) VALUES (?1, ?2, ?3, ?4, ?5)',
            [teacher.name, teacher.note, teacher.color, teacher.positionId, teacher.rateBp]
          );
          id = lastInsertId(this.db);
        }
        runSql(this.db, 'DELETE FROM teacher_subjects WHERE teacher_id = ?1', [id]);
        for (const subjectId of teacher.subjectIds) {
          runSql(
            this.db,
            'INSERT INTO teacher_subjects (teacher_id, subject_id) VALUES (?1, ?2)',
            [id, subjectId]
          );
        }
        return id;
      });
    }

    saveSubject(subject) {
      return this.transaction(() => {
        let id;
        if (subject.id != null) {
          runSql(
            this.db,
            'UPDATE subjects SET name = ?1, alias = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?3',
            [subject.name, subject.alias, subject.id]
          );
          if (this.db.getRowsModified() === 0) throw notFound('subject', subject.id);
          id = subject.id;
        } else {
          runSql(this.db, 'INSERT INTO subjects (name, alias) VALUES (?1, ?2)', [
            subject.name,
            subject.alias,
          ]);
          id = lastInsertId(this.db);
        }
        return id;
      });
    }

    savePosition(position) {
      return this.transaction(() => {
        let id;
        if (position.id != null) {
          runSql(
            this.db,
            'UPDATE positions SET name = ?1, annual_hours = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?3',
            [position.name, position.annualHours, position.id]
          );
          if (this.db.getRowsModified() === 0) throw notFound('position', position.id);
          id = position.id;
        } else {
          runSql(this.db, 'INSERT INTO positions (name, annual_hours) VALUES (?1, ?2)', [
            position.name,
            position.annualHours,
          ]);
          id = lastInsertId(this.db);
        }
        return id;
      });
    }

    saveSlotType(slotType) {
      return this.transaction(() => {
        let id;
        if (slotType.id != null) {
          runSql(
            this.db,
            `UPDATE slot_types SET name = ?1, alias = ?2, counts_as_lesson = ?3,
             updated_at = CURRENT_TIMESTAMP WHERE id = ?4`,
            [slotType.name, slotType.alias, slotType.countsAsLesson ? 1 : 0, slotType.id]
          );
          if (this.db.getRowsModified() === 0) throw notFound('slotType', slotType.id);
          id = slotType.id;
        } else {
          runSql(
            this.db,
            'INSERT INTO slot_types (name, alias, counts_as_lesson) VALUES (?1, ?2, ?3)',
            [slotType.name, slotType.alias, slotType.countsAsLesson ? 1 : 0]
          );
          id = lastInsertId(this.db);
        }
        return id;
      });
    }

    saveStream(stream) {
      return this.transaction(() => {
        let id;
        if (stream.id != null) {
          runSql(
            this.db,
            'UPDATE streams SET name = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2',
            [stream.name, stream.id]
          );
          if (this.db.getRowsModified() === 0) throw notFound('stream', stream.id);
          id = stream.id;
        } else {
          runSql(this.db, 'INSERT INTO streams (name) VALUES (?1)', [stream.name]);
          id = lastInsertId(this.db);
        }
        return id;
      });
    }

    saveGroup(group) {
      return this.transaction(() => {
        let id;
        if (group.id != null) {
          runSql(
            this.db,
            'UPDATE groups SET name = ?1, stream_id = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?3',
            [group.name, group.streamId, group.id]
          );
          if (this.db.getRowsModified() === 0) throw notFound('group', group.id);
          id = group.id;
        } else {
          runSql(this.db, 'INSERT INTO groups (name, stream_id) VALUES (?1, ?2)', [
            group.name,
            group.streamId,
          ]);
          id = lastInsertId(this.db);
        }
        return id;
      });
    }

    saveLocation(location) {
      return this.transaction(() => {
        let id;
        if (location.id != null) {
          runSql(
            this.db,
            'UPDATE locations SET name = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2',
            [location.name, location.id]
          );
          if (this.db.getRowsModified() === 0) throw notFound('location', location.id);
          id = location.id;
        } else {
          runSql(this.db, 'INSERT INTO locations (name) VALUES (?1)', [location.name]);
          id = lastInsertId(this.db);
        }
        return id;
      });
    }

    deletePosition(id) {
      this.transaction(() => {
        runSql(this.db, 'DELETE FROM positions WHERE id = ?1', [id]);
        if (this.db.getRowsModified() === 0) throw notFound('position', id);
      });
    }

    deleteSubject(id) {
      this.transaction(() => {
        runSql(this.db, 'DELETE FROM subjects WHERE id = ?1', [id]);
        if (this.db.getRowsModified() === 0) throw notFound('subject', id);
      });
    }

    deleteSlotType(id) {
      this.transaction(() => {
        const used = oneRow(this.db, 'SELECT COUNT(*) AS count FROM slots WHERE type_id = ?1', [id]);
        if (used && used.count > 0) {
          throw new DbError('Тип занятия используется в расписании и не может быть удалён');
        }
        runSql(this.db, 'DELETE FROM slot_types WHERE id = ?1', [id]);
        if (this.db.getRowsModified() === 0) throw notFound('slotType', id);
      });
    }

    deleteStream(id) {
      this.transaction(() => {
        runSql(this.db, 'DELETE FROM streams WHERE id = ?1', [id]);
        if (this.db.getRowsModified() === 0) throw notFound('stream', id);
      });
    }

    deleteGroup(id) {
      this.transaction(() => {
        runSql(this.db, 'DELETE FROM groups WHERE id = ?1', [id]);
        if (this.db.getRowsModified() === 0) throw notFound('group', id);
      });
    }

    deleteLocation(id) {
      this.transaction(() => {
        runSql(this.db, 'DELETE FROM locations WHERE id = ?1', [id]);
        if (this.db.getRowsModified() === 0) throw notFound('location', id);
      });
    }

    deleteTeacher(id) {
      this.transaction(() => {
        runSql(this.db, 'DELETE FROM teachers WHERE id = ?1', [id]);
        if (this.db.getRowsModified() === 0) throw notFound('teacher', id);
      });
    }

    saveSlot(slot) {
      return this.transaction(() => {
        const onceDate = normalizeOnceDate(slot.onceDate);
        let id;
        if (slot.id != null) {
          const previous = oneRow(
            this.db,
            'SELECT weekday, once_date FROM slots WHERE id = ?1',
            [slot.id]
          );
          if (!previous) throw notFound('slot', slot.id);

          runSql(
            this.db,
            `UPDATE slots
             SET weekday = ?1, order_index = ?2, type_id = ?3,
                 duration_minutes = ?4, rating = ?5, location_id = ?6,
                 description = ?7, once_date = ?8, topic_number = ?9,
                 subject_id = ?10, updated_at = CURRENT_TIMESTAMP
             WHERE id = ?11`,
            [
              slot.weekday,
              slot.orderIndex,
              slot.typeId,
              slot.durationMinutes,
              slot.rating,
              slot.locationId,
              slot.description,
              onceDate,
              slot.topicNumber,
              slot.subjectId,
              slot.id,
            ]
          );

          if (previous.weekday !== slot.weekday || (previous.once_date || null) !== onceDate) {
            runSql(this.db, 'DELETE FROM slot_controls WHERE slot_id = ?1', [slot.id]);
          }
          id = slot.id;
        } else {
          runSql(
            this.db,
            `INSERT INTO slots
                (weekday, order_index, type_id, duration_minutes, rating, location_id,
                 description, once_date, topic_number, subject_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)`,
            [
              slot.weekday,
              slot.orderIndex,
              slot.typeId,
              slot.durationMinutes,
              slot.rating,
              slot.locationId,
              slot.description,
              onceDate,
              slot.topicNumber,
              slot.subjectId,
            ]
          );
          id = lastInsertId(this.db);
        }

        runSql(this.db, 'DELETE FROM slot_teachers WHERE slot_id = ?1', [id]);
        for (const teacherId of slot.teacherIds) {
          runSql(
            this.db,
            'INSERT INTO slot_teachers (slot_id, teacher_id) VALUES (?1, ?2)',
            [id, teacherId]
          );
        }
        runSql(this.db, 'DELETE FROM slot_groups WHERE slot_id = ?1', [id]);
        for (const groupId of slot.groupIds) {
          runSql(this.db, 'INSERT INTO slot_groups (slot_id, group_id) VALUES (?1, ?2)', [
            id,
            groupId,
          ]);
        }
        return id;
      });
    }

    deleteSlot(id) {
      this.transaction(() => {
        runSql(this.db, 'DELETE FROM slots WHERE id = ?1', [id]);
        if (this.db.getRowsModified() === 0) throw notFound('slot', id);
      });
    }

    deleteAllSlots() {
      return this.transaction(() => {
        runSql(this.db, 'DELETE FROM slots', []);
        return this.db.getRowsModified();
      });
    }

    setSlotControl(slotId, dateIso, completed) {
      this.transaction(() => {
        if (completed) {
          runSql(this.db, 'INSERT OR IGNORE INTO slot_controls (slot_id, date) VALUES (?1, ?2)', [
            slotId,
            dateIso,
          ]);
        } else {
          runSql(this.db, 'DELETE FROM slot_controls WHERE slot_id = ?1 AND date = ?2', [
            slotId,
            dateIso,
          ]);
        }
      });
    }
  }

  global.EDU_REPO = {
    SCHEMA_VERSION,
    SCHEMA,
    REQUIRED_TABLES,
    Database,
    DbError,
    allRows,
    oneRow,
    runSql,
    lastInsertId,
    userVersion,
    notFound,
  };
})(typeof window !== 'undefined' ? window : globalThis);