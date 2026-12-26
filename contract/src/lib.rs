#![no_std]
//! AgentEscrow: escrow bounty untuk tim agen AI di Stellar (Soroban).
//!
//! Alur: pemberi kerja mengunci dana testnet + hash brief + deadline,
//! pekerja (agen) mengirim hash bukti hasil, pemberi kerja approve untuk
//! melepas dana (reputasi pekerja +1 on-chain), atau refund setelah
//! deadline lewat tanpa bukti. Sengketa diputuskan arbiter yang ditunjuk
//! saat task dibuat.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, token, Address, BytesN, Env,
};

#[derive(Clone, PartialEq, Debug)]
#[contracttype]
pub enum State {
    Open,
    Submitted,
    Disputed,
    Paid,
    Refunded,
}

#[derive(Clone)]
#[contracttype]
pub struct Task {
    pub creator: Address,
    pub worker: Address,
    pub arbiter: Address,
    pub amount: i128,
    pub brief_hash: BytesN<32>,
    pub proof_hash: Option<BytesN<32>>,
    pub deadline: u64,
    pub state: State,
}

#[derive(Clone)]
#[contracttype]
enum DataKey {
    Admin,
    Token,
    Count,
    Task(u64),
    Reputation(Address),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    InvalidAmount = 3,
    InvalidDeadline = 4,
    InvalidParties = 5,
    TaskNotFound = 6,
    WrongState = 7,
    DeadlinePassed = 8,
    DeadlineNotReached = 9,
    NotParty = 10,
}

const TTL_THRESHOLD: u32 = 100_000;
const TTL_EXTEND: u32 = 500_000;

#[contract]
pub struct AgentEscrow;

#[contractimpl]
impl AgentEscrow {
    /// Inisialisasi sekali: admin + token escrow (SAC XLM native di testnet).
    pub fn init(env: Env, admin: Address, token: Address) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::Count, &0u64);
        env.storage()
            .instance()
            .extend_ttl(TTL_THRESHOLD, TTL_EXTEND);
        Ok(())
    }

    /// Buat task dan kunci dana ke kontrak.
    pub fn create_task(
        env: Env,
        creator: Address,
        worker: Address,
        arbiter: Address,
        amount: i128,
        brief_hash: BytesN<32>,
        deadline: u64,
    ) -> Result<u64, Error> {
        creator.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if deadline <= env.ledger().timestamp() {
            return Err(Error::InvalidDeadline);
        }
        if worker == creator || arbiter == creator || arbiter == worker {
            return Err(Error::InvalidParties);
        }
        let token_addr = Self::token(&env)?;
        token::Client::new(&env, &token_addr).transfer(
            &creator,
            &env.current_contract_address(),
            &amount,
        );
        let id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::Count)
            .unwrap_or(0);
        let task = Task {
            creator,
            worker,
            arbiter,
            amount,
            brief_hash,
            proof_hash: None,
            deadline,
            state: State::Open,
        };
        env.storage().persistent().set(&DataKey::Task(id), &task);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Task(id), TTL_THRESHOLD, TTL_EXTEND);
        env.storage()
            .instance()
            .set(&DataKey::Count, &(id.checked_add(1).unwrap()));
        Ok(id)
    }

    /// Pekerja mengirim hash bukti hasil sebelum deadline.
    pub fn submit_proof(
        env: Env,
        worker: Address,
        id: u64,
        proof_hash: BytesN<32>,
    ) -> Result<(), Error> {
        worker.require_auth();
        let mut task = Self::load(&env, id)?;
        if task.worker != worker {
            return Err(Error::NotParty);
        }
        if task.state != State::Open {
            return Err(Error::WrongState);
        }
        if env.ledger().timestamp() > task.deadline {
            return Err(Error::DeadlinePassed);
        }
        task.proof_hash = Some(proof_hash);
        task.state = State::Submitted;
        Self::save(&env, id, &task);
        Ok(())
    }

    /// Pemberi kerja menyetujui bukti: dana ke pekerja, reputasi +1.
    pub fn approve(env: Env, creator: Address, id: u64) -> Result<(), Error> {
        creator.require_auth();
        let mut task = Self::load(&env, id)?;
        if task.creator != creator {
            return Err(Error::NotParty);
        }
        if task.state != State::Submitted {
            return Err(Error::WrongState);
        }
        Self::pay(&env, &task.worker.clone(), task.amount)?;
        Self::bump_reputation(&env, &task.worker.clone());
        task.state = State::Paid;
        Self::save(&env, id, &task);
        Ok(())
    }

    /// Refund ke pemberi kerja bila deadline lewat dan belum ada bukti.
    pub fn refund(env: Env, creator: Address, id: u64) -> Result<(), Error> {
        creator.require_auth();
        let mut task = Self::load(&env, id)?;
        if task.creator != creator {
            return Err(Error::NotParty);
        }
        if task.state != State::Open {
            return Err(Error::WrongState);
        }
        if env.ledger().timestamp() <= task.deadline {
            return Err(Error::DeadlineNotReached);
        }
        Self::pay(&env, &task.creator.clone(), task.amount)?;
        task.state = State::Refunded;
        Self::save(&env, id, &task);
        Ok(())
    }

    /// Salah satu pihak membuka sengketa setelah bukti terkirim.
    pub fn dispute(env: Env, caller: Address, id: u64) -> Result<(), Error> {
        caller.require_auth();
        let mut task = Self::load(&env, id)?;
        if caller != task.creator && caller != task.worker {
            return Err(Error::NotParty);
        }
        if task.state != State::Submitted {
            return Err(Error::WrongState);
        }
        task.state = State::Disputed;
        Self::save(&env, id, &task);
        Ok(())
    }

    /// Arbiter memutuskan sengketa: bayar pekerja atau refund pemberi kerja.
    pub fn resolve(
        env: Env,
        arbiter: Address,
        id: u64,
        pay_worker: bool,
    ) -> Result<(), Error> {
        arbiter.require_auth();
        let mut task = Self::load(&env, id)?;
        if task.arbiter != arbiter {
            return Err(Error::NotParty);
        }
        if task.state != State::Disputed {
            return Err(Error::WrongState);
        }
        if pay_worker {
            Self::pay(&env, &task.worker.clone(), task.amount)?;
            Self::bump_reputation(&env, &task.worker.clone());
            task.state = State::Paid;
        } else {
            Self::pay(&env, &task.creator.clone(), task.amount)?;
            task.state = State::Refunded;
        }
        Self::save(&env, id, &task);
        Ok(())
    }

    pub fn get_task(env: Env, id: u64) -> Result<Task, Error> {
        Self::load(&env, id)
    }

    pub fn reputation(env: Env, worker: Address) -> u64 {
        env.storage()
            .persistent()
            .get(&DataKey::Reputation(worker))
            .unwrap_or(0)
    }

    pub fn task_count(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::Count).unwrap_or(0)
    }

    fn token(env: &Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Token)
            .ok_or(Error::NotInitialized)
    }

    fn load(env: &Env, id: u64) -> Result<Task, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Task(id))
            .ok_or(Error::TaskNotFound)
    }

    fn save(env: &Env, id: u64, task: &Task) {
        env.storage().persistent().set(&DataKey::Task(id), task);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Task(id), TTL_THRESHOLD, TTL_EXTEND);
    }

    fn pay(env: &Env, to: &Address, amount: i128) -> Result<(), Error> {
        let token_addr = Self::token(env)?;
        token::Client::new(env, &token_addr).transfer(
            &env.current_contract_address(),
            to,
            &amount,
        );
        Ok(())
    }

    fn bump_reputation(env: &Env, worker: &Address) {
        let key = DataKey::Reputation(worker.clone());
        let current: u64 = env.storage().persistent().get(&key).unwrap_or(0);
        env.storage()
            .persistent()
            .set(&key, &current.checked_add(1).unwrap());
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND);
    }
}

#[cfg(test)]
mod test;
